//! Wire contract between the app and the server.
//!
//! Changes may only add optional fields or new event types. A breaking change needs a
//! new route version. `core` types never appear here.

use serde::{Deserialize, Serialize};

/// Body of `GET /health`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HealthResponse {
    pub status: HealthStatus,
    /// Server clock, in milliseconds since the Unix epoch.
    pub server_time_ms: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HealthStatus {
    Ok,
}

/// Body of `POST /v1/sign-in`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignInRequest {
    pub email: String,
    pub password: String,
}

/// Body of a successful `POST /v1/sign-in`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignInResponse {
    /// Session token. Send it as `Authorization: Bearer <token>` on protected routes.
    pub token: String,
    /// When the token stops working, in milliseconds since the Unix epoch.
    pub expires_at_ms: i64,
    pub member: Member,
}

/// A Team member as the API shows it. Body of `GET /v1/me`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Member {
    pub id: String,
    pub name: String,
    pub email: String,
}

/// Body of every error response.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ErrorBody {
    pub code: ErrorCode,
    /// Human-readable text; clients may show it, never parse it.
    pub message: String,
}

/// Machine-readable error kind. A code this client does not know reads as `Unknown`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    /// Sign-in with a wrong email or password, or a removed account.
    InvalidCredentials,
    /// A protected route got no token, a bad or expired one, or one for a removed account.
    Unauthorized,
    /// The request body is not valid for the route.
    BadRequest,
    /// The server failed; retrying may help.
    Internal,
    #[serde(other)]
    Unknown,
}

/// The JSON contract fixture `name` from `crates/api/fixtures/`, such as
/// `"sign_in_response.json"`. Panics on an unknown name.
#[cfg(feature = "fixtures")]
pub fn fixture(name: &str) -> &'static str {
    match name {
        "health_response.json" => include_str!("../fixtures/health_response.json"),
        "sign_in_request.json" => include_str!("../fixtures/sign_in_request.json"),
        "sign_in_response.json" => include_str!("../fixtures/sign_in_response.json"),
        "me_response.json" => include_str!("../fixtures/me_response.json"),
        "error_invalid_credentials.json" => {
            include_str!("../fixtures/error_invalid_credentials.json")
        }
        "error_unauthorized.json" => include_str!("../fixtures/error_unauthorized.json"),
        _ => panic!("no api fixture named {name}"),
    }
}
