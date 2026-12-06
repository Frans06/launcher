//! The server's request handler, independent of the Workers runtime.

use luncher_api::{
    ErrorBody, ErrorCode, HealthResponse, HealthStatus, Member, SignInRequest, SignInResponse,
};

use crate::ports::{Account, AccountStore, Clock, IdGen, PasswordHasher, normalize_email};
use crate::session;

/// HTTP method of a [`Request`]. Methods the application does not route are `Other`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    Get,
    Post,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub method: Method,
    /// URL path without query string, for example `/health`.
    pub path: String,
    /// Value of the `Authorization` header, if present.
    pub authorization: Option<String>,
    /// Request body as text, if present.
    pub body: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Response {
    pub status: u16,
    /// JSON body, if the response has one.
    pub body: Option<String>,
}

/// Shortest session key the application accepts, in bytes.
pub const MIN_SESSION_KEY_LEN: usize = 32;

/// Whether `key` is long enough to sign session tokens.
pub fn is_valid_session_key(key: &[u8]) -> bool {
    key.len() >= MIN_SESSION_KEY_LEN
}

/// Largest sign-in body the application reads, in bytes.
pub const MAX_SIGN_IN_BODY_LEN: usize = 4096;

/// Everything [`Application`] depends on.
pub struct Ports<C, I, A, P> {
    pub clock: C,
    pub ids: I,
    pub accounts: A,
    pub passwords: P,
    /// HMAC key that signs session tokens. Changing it signs every member out. A key shorter
    /// than [`MIN_SESSION_KEY_LEN`] bytes, empty included, makes sign-in and every protected
    /// route answer 500; `/health` still answers.
    pub session_key: Vec<u8>,
}

/// Routes requests. Generic over its ports so tests can inject fakes.
pub struct Application<C, I, A, P> {
    ports: Ports<C, I, A, P>,
}

impl<C: Clock, I: IdGen, A: AccountStore, P: PasswordHasher> Application<C, I, A, P> {
    pub fn new(ports: Ports<C, I, A, P>) -> Self {
        Self { ports }
    }

    pub async fn handle(&self, request: &Request) -> Response {
        match (request.method, request.path.as_str()) {
            (Method::Get, "/health") => self.health(),
            (Method::Post, "/v1/sign-in") => self.sign_in(request).await,
            (Method::Get, "/v1/me") => match self.authenticate(request).await {
                Ok(account) => json(200, &member(account)),
                Err(response) => response,
            },
            _ => Response {
                status: 404,
                body: None,
            },
        }
    }

    async fn sign_in(&self, request: &Request) -> Response {
        let Some(key) = self.session_key() else {
            return not_configured();
        };
        let Some(body) = request
            .body
            .as_deref()
            .filter(|body| body.len() <= MAX_SIGN_IN_BODY_LEN)
            .and_then(|body| serde_json::from_str::<SignInRequest>(body).ok())
        else {
            return error(400, ErrorCode::BadRequest, "body must be a sign-in request");
        };
        let email = normalize_email(&body.email);
        let account = match self.ports.accounts.find_by_email(&email).await {
            Ok(account) => account,
            Err(_) => return internal_error(),
        };
        let Some(account) = account else {
            self.ports.passwords.verify_nothing(&body.password);
            return invalid_credentials();
        };
        if !self
            .ports
            .passwords
            .verify(&body.password, &account.password_hash)
        {
            return invalid_credentials();
        }
        let now = self.ports.clock.now().unix_millis();
        let (token, claims) = session::issue(key, &account.id, now);
        json(
            200,
            &SignInResponse {
                token,
                expires_at_ms: claims.expires_at_ms,
                member: member(account),
            },
        )
    }

    /// The account behind the request's `Authorization: Bearer <token>`, or the 401 or 500
    /// response to send instead. A token is refused once it expires, once its account is
    /// removed, or once the account's password changed after the token was issued.
    async fn authenticate(&self, request: &Request) -> Result<Account, Response> {
        let key = self.session_key().ok_or_else(not_configured)?;
        let now = self.ports.clock.now().unix_millis();
        let claims = request
            .authorization
            .as_deref()
            .and_then(|header| header.strip_prefix("Bearer "))
            .and_then(|token| session::verify(key, token, now))
            .ok_or_else(unauthorized)?;
        let account = self
            .ports
            .accounts
            .find_by_id(&claims.account_id)
            .await
            .map_err(|_| internal_error())?
            .ok_or_else(unauthorized)?;
        if claims.issued_at_ms < account.password_changed_at.unix_millis() {
            return Err(unauthorized());
        }
        Ok(account)
    }

    fn session_key(&self) -> Option<&[u8]> {
        let key = self.ports.session_key.as_slice();
        is_valid_session_key(key).then_some(key)
    }

    fn health(&self) -> Response {
        let body = HealthResponse {
            status: HealthStatus::Ok,
            server_time_ms: self.ports.clock.now().unix_millis(),
        };
        json(200, &body)
    }
}

fn member(account: Account) -> Member {
    Member {
        id: account.id,
        name: account.name,
        email: account.email,
    }
}

fn invalid_credentials() -> Response {
    error(
        401,
        ErrorCode::InvalidCredentials,
        "Email or password is wrong.",
    )
}

fn unauthorized() -> Response {
    error(401, ErrorCode::Unauthorized, "Sign in again.")
}

fn not_configured() -> Response {
    error(500, ErrorCode::Internal, "the server is not configured")
}

fn internal_error() -> Response {
    error(500, ErrorCode::Internal, "the server could not answer")
}

fn error(status: u16, code: ErrorCode, message: &str) -> Response {
    json(
        status,
        &ErrorBody {
            code,
            message: message.to_owned(),
        },
    )
}

fn json(status: u16, body: &impl serde::Serialize) -> Response {
    let body = serde_json::to_string(body).expect("wire types always serialize");
    Response {
        status,
        body: Some(body),
    }
}
