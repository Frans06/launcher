//! Test doubles for the app's ports.

use std::sync::Mutex;

use luncher_api::{HealthResponse, Member, SignInRequest, SignInResponse};

use crate::api_client::{ApiClient, ApiError, BoxFuture, HttpMethod};
use crate::session::{SessionStore, StoredSession};

/// Answers every call with its configured result and records the calls it got.
pub struct FakeApiClient {
    pub health: Result<HealthResponse, String>,
    pub sign_in: Result<SignInResponse, ApiError>,
    pub me: Result<Member, ApiError>,
    /// The answer to every [`ApiClient::send`].
    pub send: Result<(u16, String), ApiError>,
    pub calls: Mutex<Vec<String>>,
}

impl Default for FakeApiClient {
    fn default() -> Self {
        let unset = || ApiError::Server("not configured in this test".to_owned());
        Self {
            health: Err("not configured in this test".to_owned()),
            sign_in: Err(unset()),
            me: Err(unset()),
            send: Err(unset()),
            calls: Mutex::default(),
        }
    }
}

impl FakeApiClient {
    pub fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }

    fn record(&self, call: String) {
        self.calls.lock().unwrap().push(call);
    }
}

impl ApiClient for FakeApiClient {
    fn server_url(&self) -> &str {
        "http://fake.test"
    }

    fn health(&self) -> BoxFuture<'_, Result<HealthResponse, String>> {
        self.record("health".to_owned());
        Box::pin(async move { self.health.clone() })
    }

    fn sign_in(&self, request: SignInRequest) -> BoxFuture<'_, Result<SignInResponse, ApiError>> {
        self.record(format!("sign_in {} {}", request.email, request.password));
        Box::pin(async move { self.sign_in.clone() })
    }

    fn me(&self, token: String) -> BoxFuture<'_, Result<Member, ApiError>> {
        self.record(format!("me {token}"));
        Box::pin(async move { self.me.clone() })
    }

    fn send(
        &self,
        method: HttpMethod,
        path: String,
        token: String,
        body: Option<String>,
    ) -> BoxFuture<'_, Result<(u16, String), ApiError>> {
        let body = body.unwrap_or_else(|| "-".to_owned());
        let method = format!("{method:?}").to_uppercase();
        self.record(format!("send {method} {path} {token} {body}"));
        Box::pin(async move { self.send.clone() })
    }
}

/// An in-memory keychain entry. `failing` makes every call fail, `failing_writes` makes
/// `save` and `clear` fail; `loads` counts `load` calls.
#[derive(Default)]
pub struct FakeSessionStore {
    pub stored: Mutex<Option<StoredSession>>,
    pub failing: bool,
    pub failing_writes: bool,
    pub loads: Mutex<usize>,
}

impl FakeSessionStore {
    pub fn holding(session: StoredSession) -> Self {
        Self {
            stored: Mutex::new(Some(session)),
            ..Self::default()
        }
    }

    pub fn stored(&self) -> Option<StoredSession> {
        self.stored.lock().unwrap().clone()
    }

    fn check_write(&self) -> Result<(), String> {
        if self.failing_writes {
            return Err("keychain refused the write".to_owned());
        }
        self.check()
    }

    fn check(&self) -> Result<(), String> {
        if self.failing {
            Err("keychain is locked".to_owned())
        } else {
            Ok(())
        }
    }
}

impl SessionStore for FakeSessionStore {
    fn load(&self) -> Result<Option<StoredSession>, String> {
        *self.loads.lock().unwrap() += 1;
        self.check()?;
        Ok(self.stored())
    }

    fn save(&self, session: &StoredSession) -> Result<(), String> {
        self.check_write()?;
        *self.stored.lock().unwrap() = Some(session.clone());
        Ok(())
    }

    fn clear(&self) -> Result<(), String> {
        self.check_write()?;
        *self.stored.lock().unwrap() = None;
        Ok(())
    }
}
