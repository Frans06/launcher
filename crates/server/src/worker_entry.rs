//! Production wiring: adapts the Workers runtime to [`Application`] and supplies
//! Cloudflare-backed ports.

use luncher_core::Timestamp;
use luncher_core::nominations::{Nomination, NominationId, NominationStatus};
use luncher_core::places::{Place, PlaceId, Restriction, RestrictionId};
use serde::Deserialize;
use worker::js_sys::{self, Function, Reflect};
use worker::wasm_bindgen::{JsCast, JsValue};
use worker::{Context, D1Database, Date, Env, Headers, console_error, event};

use crate::application::{
    Application, MIN_SESSION_KEY_LEN, Method, Ports, Request, Response, is_valid_session_key,
};
use crate::password::Argon2Hasher;
use crate::places_routes::{service_from_wire, service_to_wire};
use crate::ports::{Account, AccountStore, Clock, IdGen, PlaceStore, StoreError};

/// Reads the time from the JavaScript `Date`.
struct WorkerClock;

impl Clock for WorkerClock {
    fn now(&self) -> Timestamp {
        let millis =
            i64::try_from(Date::now().as_millis()).expect("current time fits in i64 millis");
        Timestamp::from_unix_millis(millis)
    }
}

/// Generates ids with the runtime's `crypto.randomUUID()`.
struct WorkerIdGen;

impl IdGen for WorkerIdGen {
    fn new_id(&self) -> String {
        let crypto =
            Reflect::get(&js_sys::global(), &"crypto".into()).expect("Workers expose crypto");
        let random_uuid: Function = Reflect::get(&crypto, &"randomUUID".into())
            .expect("Workers expose crypto.randomUUID")
            .unchecked_into();
        random_uuid
            .call0(&crypto)
            .ok()
            .and_then(|id| id.as_string())
            .expect("crypto.randomUUID returns a string")
    }
}

/// Reads accounts from the D1 `team_member` table.
struct D1Accounts(D1Database);

#[derive(Deserialize)]
struct TeamMemberRow {
    id: String,
    name: String,
    email: String,
    password_hash: String,
    password_changed_at: i64,
}

const SELECT_TEAM_MEMBER: &str =
    "SELECT id, name, email, password_hash, password_changed_at FROM team_member";

impl D1Accounts {
    async fn find_one(&self, column: &str, value: &str) -> Result<Option<Account>, StoreError> {
        let row: Option<TeamMemberRow> = self
            .0
            .prepare(format!("{SELECT_TEAM_MEMBER} WHERE {column} = ?1"))
            .bind(&[JsValue::from_str(value)])
            .map_err(store_error)?
            .first(None)
            .await
            .map_err(store_error)?;
        Ok(row.map(account_from_row))
    }
}

fn account_from_row(row: TeamMemberRow) -> Account {
    Account {
        id: row.id,
        name: row.name,
        email: row.email,
        password_hash: row.password_hash,
        password_changed_at: Timestamp::from_unix_millis(row.password_changed_at),
    }
}

impl AccountStore for D1Accounts {
    async fn find_by_email(&self, email: &str) -> Result<Option<Account>, StoreError> {
        self.find_one("email", email).await
    }

    async fn find_by_id(&self, id: &str) -> Result<Option<Account>, StoreError> {
        self.find_one("id", id).await
    }

    async fn list_accounts(&self) -> Result<Vec<Account>, StoreError> {
        let rows: Vec<TeamMemberRow> = self
            .0
            .prepare(SELECT_TEAM_MEMBER)
            .all()
            .await
            .map_err(store_error)?
            .results()
            .map_err(store_error)?;
        Ok(rows.into_iter().map(account_from_row).collect())
    }
}

fn store_error(error: worker::Error) -> StoreError {
    let error = StoreError(error.to_string());
    console_error!("store: {}", error.0);
    error
}

/// Reads and writes the D1 `restriction`, `member_restriction` and `place` tables.
struct D1Places(D1Database);

#[derive(Deserialize)]
struct RestrictionRow {
    id: String,
    name: String,
}

#[derive(Deserialize)]
struct RestrictionIdRow {
    restriction_id: String,
}

#[derive(Deserialize)]
struct PlaceRow {
    id: String,
    name: String,
    walk_minutes: u32,
    services: String,
    served_restriction_ids: String,
}

#[derive(Deserialize)]
struct NominationRow {
    id: String,
    place_id: String,
    nominator_id: String,
    status: String,
}

const SELECT_NOMINATION: &str = "SELECT id, place_id, nominator_id, status FROM nomination";

fn nomination_from_row(row: NominationRow) -> Result<Nomination, StoreError> {
    let status = match row.status.as_str() {
        "open" => NominationStatus::Open,
        "won" => NominationStatus::Won,
        "withdrawn" => NominationStatus::Withdrawn,
        _ => return Err(corrupt("Nomination")),
    };
    Ok(Nomination::from_parts(
        NominationId::new(row.id),
        PlaceId::new(row.place_id),
        row.nominator_id,
        status,
    ))
}

fn nomination_status(status: NominationStatus) -> &'static str {
    match status {
        NominationStatus::Open => "open",
        NominationStatus::Won => "won",
        NominationStatus::Withdrawn => "withdrawn",
    }
}

const SELECT_PLACE: &str =
    "SELECT id, name, walk_minutes, services, served_restriction_ids FROM place";

fn corrupt(what: &str) -> StoreError {
    let error = StoreError(format!("a stored {what} breaks its rules"));
    console_error!("store: {}", error.0);
    error
}

fn restriction_from_row(row: RestrictionRow) -> Result<Restriction, StoreError> {
    Restriction::new(RestrictionId::new(row.id), &row.name).map_err(|_| corrupt("Restriction"))
}

fn place_from_row(row: PlaceRow) -> Result<Place, StoreError> {
    let services: Vec<luncher_api::Service> =
        serde_json::from_str(&row.services).map_err(|_| corrupt("Place"))?;
    let served: Vec<String> =
        serde_json::from_str(&row.served_restriction_ids).map_err(|_| corrupt("Place"))?;
    Place::new(
        PlaceId::new(row.id),
        &row.name,
        row.walk_minutes,
        services.into_iter().map(service_from_wire).collect(),
        served.into_iter().map(RestrictionId::new).collect(),
    )
    .map_err(|_| corrupt("Place"))
}

impl PlaceStore for D1Places {
    async fn list_open_nominations(&self) -> Result<Vec<Nomination>, StoreError> {
        let rows: Vec<NominationRow> = self
            .0
            .prepare(format!("{SELECT_NOMINATION} WHERE status = 'open'"))
            .all()
            .await
            .map_err(store_error)?
            .results()
            .map_err(store_error)?;
        rows.into_iter().map(nomination_from_row).collect()
    }

    async fn add_nomination(&self, nomination: &Nomination) -> Result<bool, StoreError> {
        let inserted: Option<RestrictionIdRow> = self
            .0
            .prepare(
                "INSERT INTO nomination (id, place_id, nominator_id, status) \
                 VALUES (?1, ?2, ?3, ?4) \
                 ON CONFLICT (place_id, nominator_id) WHERE status = 'open' DO NOTHING \
                 RETURNING id AS restriction_id",
            )
            .bind(&[
                JsValue::from_str(nomination.id().as_str()),
                JsValue::from_str(nomination.place_id().as_str()),
                JsValue::from_str(nomination.nominator_id()),
                JsValue::from_str(nomination_status(nomination.status())),
            ])
            .map_err(store_error)?
            .first(None)
            .await
            .map_err(store_error)?;
        Ok(inserted.is_some())
    }

    async fn find_nomination(&self, id: &NominationId) -> Result<Option<Nomination>, StoreError> {
        let row: Option<NominationRow> = self
            .0
            .prepare(format!("{SELECT_NOMINATION} WHERE id = ?1"))
            .bind(&[JsValue::from_str(id.as_str())])
            .map_err(store_error)?
            .first(None)
            .await
            .map_err(store_error)?;
        row.map(nomination_from_row).transpose()
    }

    async fn save_nomination(&self, nomination: &Nomination) -> Result<(), StoreError> {
        self.0
            .prepare("UPDATE nomination SET status = ?2 WHERE id = ?1")
            .bind(&[
                JsValue::from_str(nomination.id().as_str()),
                JsValue::from_str(nomination_status(nomination.status())),
            ])
            .map_err(store_error)?
            .run()
            .await
            .map_err(store_error)?;
        Ok(())
    }

    async fn list_restrictions(&self) -> Result<Vec<Restriction>, StoreError> {
        let rows: Vec<RestrictionRow> = self
            .0
            .prepare("SELECT id, name FROM restriction")
            .all()
            .await
            .map_err(store_error)?
            .results()
            .map_err(store_error)?;
        rows.into_iter().map(restriction_from_row).collect()
    }

    async fn add_restriction(&self, restriction: &Restriction) -> Result<bool, StoreError> {
        let inserted: Option<RestrictionIdRow> = self
            .0
            .prepare(
                "INSERT INTO restriction (id, name) VALUES (?1, ?2) \
                 ON CONFLICT (name) DO NOTHING RETURNING id AS restriction_id",
            )
            .bind(&[
                JsValue::from_str(restriction.id().as_str()),
                JsValue::from_str(restriction.name()),
            ])
            .map_err(store_error)?
            .first(None)
            .await
            .map_err(store_error)?;
        Ok(inserted.is_some())
    }

    async fn member_restrictions(&self, member_id: &str) -> Result<Vec<RestrictionId>, StoreError> {
        let rows: Vec<RestrictionIdRow> = self
            .0
            .prepare("SELECT restriction_id FROM member_restriction WHERE member_id = ?1")
            .bind(&[JsValue::from_str(member_id)])
            .map_err(store_error)?
            .all()
            .await
            .map_err(store_error)?
            .results()
            .map_err(store_error)?;
        Ok(rows
            .into_iter()
            .map(|row| RestrictionId::new(row.restriction_id))
            .collect())
    }

    async fn set_member_restrictions(
        &self,
        member_id: &str,
        restriction_ids: &[RestrictionId],
    ) -> Result<(), StoreError> {
        let member = JsValue::from_str(member_id);
        let mut statements = vec![
            self.0
                .prepare("DELETE FROM member_restriction WHERE member_id = ?1")
                .bind(&[member.clone()])
                .map_err(store_error)?,
        ];
        for id in restriction_ids {
            statements.push(
                self.0
                    .prepare(
                        "INSERT INTO member_restriction (member_id, restriction_id) VALUES (?1, ?2)",
                    )
                    .bind(&[member.clone(), JsValue::from_str(id.as_str())])
                    .map_err(store_error)?,
            );
        }
        self.0.batch(statements).await.map_err(store_error)?;
        Ok(())
    }

    async fn list_places(&self) -> Result<Vec<Place>, StoreError> {
        let rows: Vec<PlaceRow> = self
            .0
            .prepare(SELECT_PLACE)
            .all()
            .await
            .map_err(store_error)?
            .results()
            .map_err(store_error)?;
        rows.into_iter().map(place_from_row).collect()
    }

    async fn find_place(&self, id: &PlaceId) -> Result<Option<Place>, StoreError> {
        let row: Option<PlaceRow> = self
            .0
            .prepare(format!("{SELECT_PLACE} WHERE id = ?1"))
            .bind(&[JsValue::from_str(id.as_str())])
            .map_err(store_error)?
            .first(None)
            .await
            .map_err(store_error)?;
        row.map(place_from_row).transpose()
    }

    async fn save_place(&self, place: &Place) -> Result<(), StoreError> {
        let services: Vec<luncher_api::Service> = place
            .services()
            .iter()
            .copied()
            .map(service_to_wire)
            .collect();
        let served: Vec<&str> = place.served().iter().map(RestrictionId::as_str).collect();
        self.0
            .prepare(
                "INSERT INTO place (id, name, walk_minutes, services, served_restriction_ids) \
                 VALUES (?1, ?2, ?3, ?4, ?5) \
                 ON CONFLICT (id) DO UPDATE SET name = excluded.name, \
                 walk_minutes = excluded.walk_minutes, services = excluded.services, \
                 served_restriction_ids = excluded.served_restriction_ids",
            )
            .bind(&[
                JsValue::from_str(place.id().as_str()),
                JsValue::from_str(place.name()),
                JsValue::from_f64(f64::from(place.walk_minutes())),
                JsValue::from_str(&serde_json::to_string(&services).expect("services serialize")),
                JsValue::from_str(&serde_json::to_string(&served).expect("ids serialize")),
            ])
            .map_err(store_error)?
            .run()
            .await
            .map_err(store_error)?;
        Ok(())
    }
}

/// `SESSION_SECRET` as bytes. Unset or shorter than [`MIN_SESSION_KEY_LEN`] is logged; the
/// application then refuses sign-in and protected routes.
fn session_key(env: &Env) -> Vec<u8> {
    let secret = env
        .secret("SESSION_SECRET")
        .map(|secret| secret.to_string())
        .unwrap_or_default();
    if !is_valid_session_key(secret.as_bytes()) {
        console_error!("SESSION_SECRET must be set and at least {MIN_SESSION_KEY_LEN} bytes");
    }
    secret.into_bytes()
}

#[event(fetch)]
async fn fetch(
    mut req: worker::Request,
    env: Env,
    _ctx: Context,
) -> worker::Result<worker::Response> {
    let session_key = session_key(&env);
    let app = Application::new(Ports {
        clock: WorkerClock,
        ids: WorkerIdGen,
        accounts: D1Accounts(env.d1("DB")?),
        passwords: Argon2Hasher,
        places: D1Places(env.d1("DB")?),
        session_key,
    });
    let body = req.text().await?;
    let request = Request {
        method: method(req.method()),
        path: req.path(),
        authorization: req.headers().get("authorization")?,
        body: (!body.is_empty()).then_some(body),
    };
    to_worker(app.handle(&request).await)
}

fn method(method: worker::Method) -> Method {
    match method {
        worker::Method::Get => Method::Get,
        worker::Method::Post => Method::Post,
        worker::Method::Put => Method::Put,
        worker::Method::Delete => Method::Delete,
        _ => Method::Other,
    }
}

fn to_worker(response: Response) -> worker::Result<worker::Response> {
    match response.body {
        Some(body) => {
            let headers = Headers::new();
            headers.set("content-type", "application/json")?;
            Ok(worker::Response::ok(body)?
                .with_status(response.status)
                .with_headers(headers))
        }
        None => Ok(worker::Response::empty()?.with_status(response.status)),
    }
}
