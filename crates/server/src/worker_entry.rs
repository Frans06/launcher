//! Production wiring: adapts the Workers runtime to [`Application`] and supplies
//! Cloudflare-backed ports.

use luncher_api::LunchEvent;
use luncher_core::Timestamp;
use luncher_core::ballot::{Settings, Visit};
use luncher_core::lunch::{
    Attendee, Format, Lunch, LunchDate, LunchRecord, LunchResult, LunchStatus, Vote,
};
use luncher_core::nominations::{Nomination, NominationId, NominationStatus};
use luncher_core::places::{Location, Place, PlaceId, Restriction, RestrictionId};
use serde::Deserialize;
use worker::js_sys::{self, Function, Reflect};
use worker::wasm_bindgen::{self, JsCast, JsValue};
use worker::{
    Context, D1Database, Date, DurableObject, Env, Headers, State, WebSocket,
    WebSocketIncomingMessage, WebSocketPair, console_error, durable_object, event,
};

use crate::application::{
    Application, MIN_SESSION_KEY_LEN, MapConfig, Method, Ports, Request, Response,
    is_valid_session_key,
};
use crate::password::Argon2Hasher;
use crate::places_routes::{service_from_wire, service_to_wire};
use crate::ports::{
    Account, AccountStore, Clock, IdGen, LunchStore, Notifier, PlaceStore, SignInLimiter,
    StoreError,
};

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
    latitude: Option<f64>,
    longitude: Option<f64>,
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

const SELECT_PLACE: &str = "SELECT id, name, walk_minutes, services, served_restriction_ids, \
     latitude, longitude FROM place";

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
    let place = Place::new(
        PlaceId::new(row.id),
        &row.name,
        row.walk_minutes,
        services.into_iter().map(service_from_wire).collect(),
        served.into_iter().map(RestrictionId::new).collect(),
    )
    .map_err(|_| corrupt("Place"))?;
    let location = stored_location(row.latitude, row.longitude, "Place")?;
    Ok(place.with_location(location))
}

/// The Location two nullable columns hold: `None` when both are null, an error when only
/// one is or a value is out of range.
fn stored_location(
    latitude: Option<f64>,
    longitude: Option<f64>,
    what: &str,
) -> Result<Option<Location>, StoreError> {
    match (latitude, longitude) {
        (None, None) => Ok(None),
        (Some(lat), Some(lng)) => Location::new(lat, lng).map(Some).map_err(|_| corrupt(what)),
        _ => Err(corrupt(what)),
    }
}

/// `location` as the values of a latitude and a longitude column.
fn location_values(location: Option<Location>) -> [JsValue; 2] {
    match location {
        Some(location) => [
            JsValue::from_f64(location.lat()),
            JsValue::from_f64(location.lng()),
        ],
        None => [JsValue::NULL, JsValue::NULL],
    }
}

#[derive(Deserialize)]
struct OfficeRow {
    office_latitude: Option<f64>,
    office_longitude: Option<f64>,
}

impl PlaceStore for D1Places {
    async fn office_location(&self) -> Result<Option<Location>, StoreError> {
        let row: Option<OfficeRow> = self
            .0
            .prepare("SELECT office_latitude, office_longitude FROM settings WHERE id = 1")
            .first(None)
            .await
            .map_err(store_error)?;
        match row {
            Some(row) => stored_location(row.office_latitude, row.office_longitude, "office"),
            None => Ok(None),
        }
    }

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
        let [latitude, longitude] = location_values(place.location());
        self.0
            .prepare(
                "INSERT INTO place (id, name, walk_minutes, services, served_restriction_ids, \
                 latitude, longitude) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7) \
                 ON CONFLICT (id) DO UPDATE SET name = excluded.name, \
                 walk_minutes = excluded.walk_minutes, services = excluded.services, \
                 served_restriction_ids = excluded.served_restriction_ids, \
                 latitude = excluded.latitude, longitude = excluded.longitude",
            )
            .bind(&[
                JsValue::from_str(place.id().as_str()),
                JsValue::from_str(place.name()),
                JsValue::from_f64(f64::from(place.walk_minutes())),
                JsValue::from_str(&serde_json::to_string(&services).expect("services serialize")),
                JsValue::from_str(&serde_json::to_string(&served).expect("ids serialize")),
                latitude,
                longitude,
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

/// Reads and writes the D1 `lunch` and `attendance` tables.
struct D1Lunches(D1Database);

#[derive(Deserialize)]
struct LunchRow {
    date: String,
    format: String,
    departure_time: i64,
    started_by: String,
    format_locked: i64,
    status: String,
    winner_place_id: Option<String>,
}

#[derive(Deserialize)]
struct VoteRow {
    member_id: String,
    approved_place_ids: String,
}

#[derive(Deserialize)]
struct AttendanceRow {
    member_id: String,
    time_limit: Option<i64>,
}

fn format_name(format: Format) -> &'static str {
    match format {
        Format::EatOut => "eat_out",
        Format::OrderIn => "order_in",
    }
}

fn status_name(status: LunchStatus) -> &'static str {
    match status {
        LunchStatus::Open => "open",
        LunchStatus::Closed => "closed",
    }
}

impl D1Lunches {
    fn attendee_and_vote_statements(
        &self,
        lunch: &Lunch,
    ) -> Result<Vec<worker::D1PreparedStatement>, StoreError> {
        let date = JsValue::from_str(lunch.date().as_str());
        let mut statements = vec![
            self.0
                .prepare("DELETE FROM attendance WHERE lunch_date = ?1")
                .bind(&[date.clone()])
                .map_err(store_error)?,
        ];
        for (position, attendee) in lunch.attendees().iter().enumerate() {
            let time_limit = attendee.time_limit().map_or(JsValue::NULL, |limit| {
                JsValue::from_f64(limit.unix_millis() as f64)
            });
            statements.push(
                self.0
                    .prepare(
                        "INSERT INTO attendance (lunch_date, member_id, position, time_limit) \
                         VALUES (?1, ?2, ?3, ?4)",
                    )
                    .bind(&[
                        date.clone(),
                        JsValue::from_str(attendee.member_id()),
                        JsValue::from_f64(position as f64),
                        time_limit,
                    ])
                    .map_err(store_error)?,
            );
        }
        statements.push(
            self.0
                .prepare("DELETE FROM vote WHERE lunch_date = ?1")
                .bind(&[date.clone()])
                .map_err(store_error)?,
        );
        for (position, vote) in lunch.votes().iter().enumerate() {
            let approved: Vec<&str> = vote.approved().iter().map(PlaceId::as_str).collect();
            let approved = serde_json::to_string(&approved).expect("strings always serialize");
            statements.push(
                self.0
                    .prepare(
                        "INSERT INTO vote (lunch_date, member_id, position, approved_place_ids) \
                         VALUES (?1, ?2, ?3, ?4)",
                    )
                    .bind(&[
                        date.clone(),
                        JsValue::from_str(vote.member_id()),
                        JsValue::from_f64(position as f64),
                        JsValue::from_str(&approved),
                    ])
                    .map_err(store_error)?,
            );
        }
        Ok(statements)
    }

    /// Statements that replace the stored Lunch of `lunch`'s date, with its Attendees and
    /// Votes.
    fn update_statements(
        &self,
        lunch: &Lunch,
    ) -> Result<Vec<worker::D1PreparedStatement>, StoreError> {
        let mut statements = vec![
            self.0
                .prepare(
                    "UPDATE lunch SET format = ?2, departure_time = ?3, started_by = ?4, \
                     format_locked = ?5, status = ?6, winner_place_id = ?7 WHERE date = ?1",
                )
                .bind(&Self::lunch_values(lunch))
                .map_err(store_error)?,
        ];
        statements.extend(self.attendee_and_vote_statements(lunch)?);
        Ok(statements)
    }

    fn lunch_values(lunch: &Lunch) -> [JsValue; 7] {
        [
            JsValue::from_str(lunch.date().as_str()),
            JsValue::from_str(format_name(lunch.format())),
            JsValue::from_f64(lunch.departure_time().unix_millis() as f64),
            JsValue::from_str(lunch.started_by()),
            JsValue::from_f64(if lunch.format_locked() { 1.0 } else { 0.0 }),
            JsValue::from_str(status_name(lunch.status())),
            match lunch.result() {
                Some(LunchResult::Winner(place_id)) => JsValue::from_str(place_id.as_str()),
                _ => JsValue::NULL,
            },
        ]
    }
}

#[derive(Deserialize)]
struct VisitRow {
    place_id: String,
    date: String,
}

#[derive(Deserialize)]
struct SettingsRow {
    recent_winners_count: u32,
    voting_close_lead_minutes: u32,
    eat_minutes: u32,
}

impl LunchStore for D1Lunches {
    async fn list_visits(&self) -> Result<Vec<Visit>, StoreError> {
        let rows: Vec<VisitRow> = self
            .0
            .prepare("SELECT place_id, date FROM visit")
            .all()
            .await
            .map_err(store_error)?
            .results()
            .map_err(store_error)?;
        rows.into_iter()
            .map(|row| {
                let date = LunchDate::parse(&row.date).ok_or_else(|| corrupt("Visit"))?;
                Ok(Visit::new(PlaceId::new(row.place_id), date))
            })
            .collect()
    }

    async fn settings(&self) -> Result<Settings, StoreError> {
        let row: Option<SettingsRow> = self
            .0
            .prepare(
                "SELECT recent_winners_count, voting_close_lead_minutes, eat_minutes \
                 FROM settings WHERE id = 1",
            )
            .first(None)
            .await
            .map_err(store_error)?;
        Ok(row.map_or_else(Settings::default, |row| Settings {
            recent_winners_count: row.recent_winners_count as usize,
            voting_close_lead_minutes: row.voting_close_lead_minutes,
            eat_minutes: row.eat_minutes,
        }))
    }

    async fn find_lunch(&self, date: &LunchDate) -> Result<Option<Lunch>, StoreError> {
        let key = JsValue::from_str(date.as_str());
        let row: Option<LunchRow> = self
            .0
            .prepare(
                "SELECT date, format, departure_time, started_by, format_locked, status, \
                 winner_place_id \
                 FROM lunch WHERE date = ?1",
            )
            .bind(&[key.clone()])
            .map_err(store_error)?
            .first(None)
            .await
            .map_err(store_error)?;
        let Some(row) = row else {
            return Ok(None);
        };
        let attendees: Vec<AttendanceRow> = self
            .0
            .prepare(
                "SELECT member_id, time_limit FROM attendance \
                 WHERE lunch_date = ?1 ORDER BY position",
            )
            .bind(&[key.clone()])
            .map_err(store_error)?
            .all()
            .await
            .map_err(store_error)?
            .results()
            .map_err(store_error)?;
        let vote_rows: Vec<VoteRow> = self
            .0
            .prepare(
                "SELECT member_id, approved_place_ids FROM vote \
                 WHERE lunch_date = ?1 ORDER BY position",
            )
            .bind(&[key])
            .map_err(store_error)?
            .all()
            .await
            .map_err(store_error)?
            .results()
            .map_err(store_error)?;
        let mut votes = Vec::with_capacity(vote_rows.len());
        for row in vote_rows {
            let approved: Vec<String> =
                serde_json::from_str(&row.approved_place_ids).map_err(|_| corrupt("Vote"))?;
            votes.push(Vote::new(
                row.member_id,
                approved.into_iter().map(PlaceId::new).collect(),
            ));
        }
        let format = match row.format.as_str() {
            "eat_out" => Format::EatOut,
            "order_in" => Format::OrderIn,
            _ => return Err(corrupt("Lunch")),
        };
        let status = match row.status.as_str() {
            "open" => LunchStatus::Open,
            "closed" => LunchStatus::Closed,
            _ => return Err(corrupt("Lunch")),
        };
        let result = match status {
            LunchStatus::Open => None,
            LunchStatus::Closed => Some(match row.winner_place_id {
                Some(place_id) => LunchResult::Winner(PlaceId::new(place_id)),
                None => LunchResult::NoWinner,
            }),
        };
        Ok(Some(Lunch::restore(LunchRecord {
            date: LunchDate::parse(&row.date).ok_or_else(|| corrupt("Lunch"))?,
            format,
            departure_time: Timestamp::from_unix_millis(row.departure_time),
            started_by: row.started_by,
            format_locked: row.format_locked != 0,
            status,
            attendees: attendees
                .into_iter()
                .map(|row| {
                    Attendee::new(
                        row.member_id,
                        row.time_limit.map(Timestamp::from_unix_millis),
                    )
                })
                .collect(),
            votes,
            result,
        })))
    }

    async fn insert_lunch(&self, lunch: &Lunch) -> Result<bool, StoreError> {
        let inserted: Option<RestrictionIdRow> = self
            .0
            .prepare(
                "INSERT INTO lunch (date, format, departure_time, started_by, format_locked, \
                 status, winner_place_id) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7) \
                 ON CONFLICT (date) DO NOTHING \
                 RETURNING date AS restriction_id",
            )
            .bind(&Self::lunch_values(lunch))
            .map_err(store_error)?
            .first(None)
            .await
            .map_err(store_error)?;
        if inserted.is_none() {
            return Ok(false);
        }
        self.0
            .batch(self.attendee_and_vote_statements(lunch)?)
            .await
            .map_err(store_error)?;
        Ok(true)
    }

    async fn update_lunch(&self, lunch: &Lunch) -> Result<(), StoreError> {
        let statements = self.update_statements(lunch)?;
        self.0.batch(statements).await.map_err(store_error)?;
        Ok(())
    }

    async fn record_result(
        &self,
        lunch: &Lunch,
        won: &[NominationId],
        visit: Option<&Visit>,
    ) -> Result<(), StoreError> {
        let mut statements = self.update_statements(lunch)?;
        for nomination_id in won {
            statements.push(
                self.0
                    .prepare(
                        "UPDATE nomination SET status = 'won' WHERE id = ?1 AND status = 'open'",
                    )
                    .bind(&[JsValue::from_str(nomination_id.as_str())])
                    .map_err(store_error)?,
            );
        }
        if let Some(visit) = visit {
            statements.push(
                self.0
                    .prepare(
                        "INSERT INTO visit (place_id, date) VALUES (?1, ?2) \
                         ON CONFLICT DO NOTHING",
                    )
                    .bind(&[
                        JsValue::from_str(visit.place_id().as_str()),
                        JsValue::from_str(visit.date().as_str()),
                    ])
                    .map_err(store_error)?,
            );
        }
        self.0.batch(statements).await.map_err(store_error)?;
        Ok(())
    }
}

/// Sends nothing. Routes outside a Lunch Durable Object change no Lunch.
struct NoNotifier;

impl Notifier for NoNotifier {
    async fn notify(&self, _event: &LunchEvent) {}
}

/// Sends each event to the WebSockets a Lunch Durable Object holds.
struct SocketNotifier(Vec<WebSocket>);

impl Notifier for SocketNotifier {
    async fn notify(&self, event: &LunchEvent) {
        let text = serde_json::to_string(event).expect("wire types always serialize");
        for socket in &self.0 {
            if let Err(error) = socket.send_with_str(&text) {
                console_error!("notifier: {error}");
            }
        }
    }
}

/// Counts sign-in attempts with the Workers Rate Limiting bindings `SIGN_IN_EMAIL_LIMIT`,
/// keyed by client IP and email, and `SIGN_IN_IP_LIMIT`, keyed by client IP. Their limits
/// live in `wrangler.toml`.
struct WorkerSignInLimiter(Env);

impl WorkerSignInLimiter {
    async fn allow_key(&self, binding: &str, key: String) -> bool {
        let outcome = match self.0.rate_limiter(binding) {
            Ok(limiter) => limiter.limit(key).await,
            Err(error) => Err(error),
        };
        outcome.map_or_else(
            |error| {
                console_error!("sign-in limiter {binding}: {error}");
                true
            },
            |outcome| outcome.success,
        )
    }
}

impl SignInLimiter for WorkerSignInLimiter {
    async fn allow(&self, client: Option<&str>, email: &str) -> bool {
        let client = client.unwrap_or("unknown");
        self.allow_key("SIGN_IN_IP_LIMIT", client.to_owned()).await
            && self
                .allow_key("SIGN_IN_EMAIL_LIMIT", format!("{client} {email}"))
                .await
    }
}

type WorkerApplication<N> = Application<
    WorkerClock,
    WorkerIdGen,
    D1Accounts,
    Argon2Hasher,
    D1Places,
    D1Lunches,
    N,
    WorkerSignInLimiter,
>;

fn application<N: Notifier>(env: &Env, notifier: N) -> worker::Result<WorkerApplication<N>> {
    Ok(Application::new(Ports {
        clock: WorkerClock,
        ids: WorkerIdGen,
        accounts: D1Accounts(env.d1("DB")?),
        passwords: Argon2Hasher,
        places: D1Places(env.d1("DB")?),
        lunches: D1Lunches(env.d1("DB")?),
        notifier,
        sign_in_limiter: WorkerSignInLimiter(env.clone()),
        session_key: session_key(env),
        map: MapConfig {
            api_key: env
                .secret("GOOGLE_MAPS_API_KEY")
                .ok()
                .map(|key| key.to_string()),
            map_id: env.var("GOOGLE_MAPS_MAP_ID").ok().map(|id| id.to_string()),
        },
    }))
}

async fn serve<N: Notifier>(
    app: &WorkerApplication<N>,
    mut req: worker::Request,
) -> worker::Result<worker::Response> {
    let body = req.text().await?;
    let request = Request {
        method: method(req.method()),
        path: req.path(),
        query: req.url()?.query().map(str::to_owned),
        client: req.headers().get("cf-connecting-ip")?,
        authorization: req.headers().get("authorization")?,
        body: (!body.is_empty()).then_some(body),
    };
    to_worker(app.handle(&request).await)
}

/// The `{date}` of a `/v1/lunches/{date}/...` path.
fn lunch_date(path: &str) -> Option<&str> {
    let mut segments = path.strip_prefix("/v1/lunches/")?.split('/');
    segments.next().filter(|date| !date.is_empty())
}

#[event(fetch)]
async fn fetch(req: worker::Request, env: Env, _ctx: Context) -> worker::Result<worker::Response> {
    if let Some(date) = lunch_date(&req.path()) {
        if LunchDate::parse(date).is_none() {
            return to_worker(crate::application::error(
                400,
                luncher_api::ErrorCode::BadRequest,
                "the date must be a real day as YYYY-MM-DD",
            ));
        }
        let stub = env
            .durable_object("LUNCH")?
            .id_from_name(date)?
            .get_stub()?;
        return stub.fetch_with_request(req).await;
    }
    serve(&application(&env, NoNotifier)?, req).await
}

/// One day's Lunch. Runs that day's routes one request at a time and holds the WebSockets
/// of the apps connected to `/v1/lunches/{date}/events`.
#[durable_object]
pub struct LunchRoom {
    state: State,
    env: Env,
    commands: futures_util::lock::Mutex<()>,
}

/// Durable Object storage key of the Lunch's date, for the alarm.
const DATE_KEY: &str = "date";

impl LunchRoom {
    /// Sets the alarm to when voting on the Lunch of `date` closes, or clears it when the
    /// day has no open Lunch.
    async fn arm_alarm<N: Notifier>(
        &self,
        app: &WorkerApplication<N>,
        date: &LunchDate,
    ) -> worker::Result<()> {
        let storage = self.state.storage();
        let closes_at = app
            .voting_closes_at(date)
            .await
            .map_err(|error| worker::Error::RustError(error.0))?;
        match closes_at {
            Some(closes_at) => {
                let offset = closes_at.unix_millis() - js_sys::Date::now() as i64;
                storage.set_alarm(offset.max(0)).await
            }
            None => storage.delete_alarm().await,
        }
    }
}

impl DurableObject for LunchRoom {
    fn new(state: State, env: Env) -> Self {
        Self {
            state,
            env,
            commands: futures_util::lock::Mutex::new(()),
        }
    }

    async fn fetch(&self, req: worker::Request) -> worker::Result<worker::Response> {
        let app = application(&self.env, SocketNotifier(self.state.get_websockets()))?;
        if req.path().ends_with("/events") && req.path().matches('/').count() == 4 {
            let upgrade = req.headers().get("upgrade")?;
            if !upgrade.is_some_and(|value| value.eq_ignore_ascii_case("websocket")) {
                return Ok(worker::Response::empty()?.with_status(426));
            }
            let request = Request {
                method: Method::Get,
                path: req.path(),
                query: None,
                client: None,
                authorization: req.headers().get("authorization")?,
                body: None,
            };
            if let Err(response) = app.authenticate(&request).await {
                return to_worker(response);
            }
            let pair = WebSocketPair::new()?;
            self.state.accept_web_socket(&pair.server);
            return worker::Response::from_websocket(pair.client);
        }
        let _one_at_a_time = self.commands.lock().await;
        let date = lunch_date(&req.path()).and_then(LunchDate::parse);
        let response = serve(&app, req).await?;
        if let Some(date) = date {
            self.state.storage().put(DATE_KEY, date.as_str()).await?;
            self.arm_alarm(&app, &date).await?;
        }
        Ok(response)
    }

    /// Closes voting on this Lunch. A store failure fails the alarm, so the runtime retries
    /// it.
    async fn alarm(&self) -> worker::Result<worker::Response> {
        let _one_at_a_time = self.commands.lock().await;
        let Some(date) = self.state.storage().get::<String>(DATE_KEY).await? else {
            return worker::Response::ok("no Lunch");
        };
        let date = LunchDate::parse(&date).ok_or("the stored date is not a day")?;
        let app = application(&self.env, SocketNotifier(self.state.get_websockets()))?;
        app.close_voting(&date)
            .await
            .map_err(|error| worker::Error::RustError(error.0))?;
        worker::Response::ok("closed")
    }

    async fn websocket_message(
        &self,
        _ws: WebSocket,
        _message: WebSocketIncomingMessage,
    ) -> worker::Result<()> {
        Ok(())
    }

    async fn websocket_close(
        &self,
        ws: WebSocket,
        code: usize,
        reason: String,
        _was_clean: bool,
    ) -> worker::Result<()> {
        let code = u16::try_from(code).unwrap_or(1000);
        let _ = ws.close(Some(code), Some(reason));
        Ok(())
    }

    async fn websocket_error(&self, _ws: WebSocket, error: worker::Error) -> worker::Result<()> {
        console_error!("websocket: {error}");
        Ok(())
    }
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
