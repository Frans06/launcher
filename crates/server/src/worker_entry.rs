//! Production wiring: adapts the Workers runtime to [`Application`] and supplies
//! Cloudflare-backed ports.

use luncher_core::Timestamp;
use serde::Deserialize;
use worker::js_sys::{self, Function, Reflect};
use worker::wasm_bindgen::{JsCast, JsValue};
use worker::{Context, D1Database, Date, Env, Headers, console_error, event};

use crate::application::{
    Application, MIN_SESSION_KEY_LEN, Method, Ports, Request, Response, is_valid_session_key,
};
use crate::password::Argon2Hasher;
use crate::ports::{Account, AccountStore, Clock, IdGen, StoreError};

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
        Ok(row.map(|row| Account {
            id: row.id,
            name: row.name,
            email: row.email,
            password_hash: row.password_hash,
            password_changed_at: Timestamp::from_unix_millis(row.password_changed_at),
        }))
    }
}

impl AccountStore for D1Accounts {
    async fn find_by_email(&self, email: &str) -> Result<Option<Account>, StoreError> {
        self.find_one("email", email).await
    }

    async fn find_by_id(&self, id: &str) -> Result<Option<Account>, StoreError> {
        self.find_one("id", id).await
    }
}

fn store_error(error: worker::Error) -> StoreError {
    let error = StoreError(error.to_string());
    console_error!("account store: {}", error.0);
    error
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
