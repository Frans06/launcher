//! The server's request handler, independent of the Workers runtime.

use luncher_api::{
    ErrorBody, ErrorCode, GoogleMapsAccess, HealthResponse, HealthStatus, MapConfigResponse,
    Member, SignInRequest, SignInResponse,
};

use crate::places_routes::location_to_wire;
use crate::ports::{
    Account, AccountStore, Clock, IdGen, LunchStore, Notifier, PasswordHasher, PlaceStore,
    SignInLimiter, normalize_email,
};
use crate::session;

/// HTTP method of a [`Request`]. Methods the application does not route are `Other`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    Get,
    Post,
    Put,
    Delete,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub method: Method,
    /// URL path without query string, for example `/health`.
    pub path: String,
    /// URL query string without the `?`, if present.
    pub query: Option<String>,
    /// IP address of the client, if known.
    pub client: Option<String>,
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

/// Largest body any other route reads, in bytes.
pub const MAX_BODY_LEN: usize = 64 * 1024;

/// Everything [`Application`] depends on.
pub struct Ports<C, I, A, P, S, L, N, R> {
    pub clock: C,
    pub ids: I,
    pub accounts: A,
    pub passwords: P,
    pub places: S,
    pub lunches: L,
    /// Reaches the apps connected to the day of the Lunch this application serves.
    pub notifier: N,
    /// Counts sign-in attempts before any password work.
    pub sign_in_limiter: R,
    /// HMAC key that signs session tokens. Changing it signs every member out. A key shorter
    /// than [`MIN_SESSION_KEY_LEN`] bytes, empty included, makes sign-in and every protected
    /// route answer 500; `/health` still answers.
    pub session_key: Vec<u8>,
    /// What `GET /v1/map-config` gives signed-in members to load the Google map.
    pub map: MapConfig,
}

/// The Google Maps settings the server holds. An unset or empty field makes
/// `GET /v1/map-config` answer "not configured".
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MapConfig {
    /// Maps JavaScript API key.
    pub api_key: Option<String>,
    /// Map ID that Advanced Markers need.
    pub map_id: Option<String>,
}

/// Routes requests. Generic over its ports so tests can inject fakes.
pub struct Application<C, I, A, P, S, L, N, R> {
    pub(crate) ports: Ports<C, I, A, P, S, L, N, R>,
}

impl<C, I, A, P, S, L, N, R> Application<C, I, A, P, S, L, N, R>
where
    C: Clock,
    I: IdGen,
    A: AccountStore,
    P: PasswordHasher,
    S: PlaceStore,
    L: LunchStore,
    N: Notifier,
    R: SignInLimiter,
{
    pub fn new(ports: Ports<C, I, A, P, S, L, N, R>) -> Self {
        Self { ports }
    }

    /// Answers `request`. An unknown path, or a known path with a method it does not take,
    /// answers 404 with no body; protected paths check the token first. No route changes
    /// the office location.
    pub async fn handle(&self, request: &Request) -> Response {
        let Some(path) = request.path.strip_prefix('/') else {
            return not_found_empty();
        };
        let segments: Vec<&str> = path.split('/').collect();
        if segments.iter().any(|segment| segment.is_empty()) {
            return not_found_empty();
        }
        match segments.as_slice() {
            ["health"] if request.method == Method::Get => self.health(),
            ["v1", "sign-in"] if request.method == Method::Post => self.sign_in(request).await,
            ["v1", "me"] if request.method == Method::Get => match self.authenticate(request).await
            {
                Ok(account) => json(200, &member(account)),
                Err(response) => response,
            },
            ["v1", "restrictions"]
            | ["v1", "places"]
            | ["v1", "places", _]
            | ["v1", "members", _, "restrictions"]
            | ["v1", "nominations"]
            | ["v1", "nominations", _] => {
                let account = match self.authenticate(request).await {
                    Ok(account) => account,
                    Err(response) => return response,
                };
                self.places_route(request, &segments, &account).await
            }
            ["v1", "map-config"] if request.method == Method::Get => {
                match self.authenticate(request).await {
                    Ok(_) => self.map_config().await,
                    Err(response) => response,
                }
            }
            ["v1", "lunches", date] if request.method == Method::Get => {
                match self.authenticate(request).await {
                    Ok(_) => self.lunch_route(request, date, None).await,
                    Err(response) => response,
                }
            }
            ["v1", "lunches", date, "ballot"] if request.method == Method::Get => {
                match self.authenticate(request).await {
                    Ok(account) => self.ballot_route(request, date, &account).await,
                    Err(response) => response,
                }
            }
            ["v1", "lunches", date, "commands"] if request.method == Method::Post => {
                match self.authenticate(request).await {
                    Ok(account) => self.lunch_route(request, date, Some(&account)).await,
                    Err(response) => response,
                }
            }
            _ => not_found_empty(),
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
        if !self
            .ports
            .sign_in_limiter
            .allow(request.client.as_deref(), &email)
            .await
        {
            return rate_limited();
        }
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
    pub(crate) async fn authenticate(&self, request: &Request) -> Result<Account, Response> {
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

    /// The Google Maps key and map ID, or `google: null` when either is unset or empty, and
    /// the office location from the store.
    async fn map_config(&self) -> Response {
        let office = match self.ports.places.office_location().await {
            Ok(office) => office,
            Err(_) => return internal_error(),
        };
        let set = |value: &Option<String>| value.clone().filter(|value| !value.is_empty());
        let google = set(&self.ports.map.api_key)
            .zip(set(&self.ports.map.map_id))
            .map(|(api_key, map_id)| GoogleMapsAccess { api_key, map_id });
        json(
            200,
            &MapConfigResponse {
                google,
                office: office.map(location_to_wire),
            },
        )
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

/// The JSON body of `request` as `T`, or a 400 response when it is missing, over
/// [`MAX_BODY_LEN`] bytes or not a `T`.
pub(crate) fn parse_body<T: serde::de::DeserializeOwned>(request: &Request) -> Result<T, Response> {
    request
        .body
        .as_deref()
        .filter(|body| body.len() <= MAX_BODY_LEN)
        .and_then(|body| serde_json::from_str(body).ok())
        .ok_or_else(|| {
            error(
                400,
                ErrorCode::BadRequest,
                "the body is not valid for this route",
            )
        })
}

pub(crate) fn no_content() -> Response {
    Response {
        status: 204,
        body: None,
    }
}

pub(crate) fn not_found_empty() -> Response {
    Response {
        status: 404,
        body: None,
    }
}

fn invalid_credentials() -> Response {
    error(
        401,
        ErrorCode::InvalidCredentials,
        "Email or password is wrong.",
    )
}

fn rate_limited() -> Response {
    error(
        429,
        ErrorCode::RateLimited,
        "Too many sign-in attempts. Try again in a minute.",
    )
}

fn unauthorized() -> Response {
    error(401, ErrorCode::Unauthorized, "Sign in again.")
}

fn not_configured() -> Response {
    error(500, ErrorCode::Internal, "the server is not configured")
}

pub(crate) fn internal_error() -> Response {
    error(500, ErrorCode::Internal, "the server could not answer")
}

pub(crate) fn error(status: u16, code: ErrorCode, message: &str) -> Response {
    json(
        status,
        &ErrorBody {
            code,
            message: message.to_owned(),
        },
    )
}

pub(crate) fn json(status: u16, body: &impl serde::Serialize) -> Response {
    let body = serde_json::to_string(body).expect("wire types always serialize");
    Response {
        status,
        body: Some(body),
    }
}
