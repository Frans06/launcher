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

/// A Restriction on the team's shared list. `GET /v1/restrictions` returns a list of them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Restriction {
    pub id: String,
    pub name: String,
}

/// Body of `POST /v1/restrictions`, which answers 201 with the new [`Restriction`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreateRestrictionRequest {
    pub name: String,
}

/// A member's own Restrictions. Body of `GET` and `PUT /v1/members/{member_id}/restrictions`;
/// the `PUT` replaces the whole list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemberRestrictions {
    pub restriction_ids: Vec<String>,
}

/// How a Place can feed the team.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Service {
    DineIn,
    Takeaway,
    Delivery,
}

/// A Place as the API shows it. `GET /v1/places` returns a list of them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Place {
    pub id: String,
    pub name: String,
    /// One-way walking minutes from the office.
    pub walk_minutes: u32,
    pub services: Vec<Service>,
    /// Restrictions marked as served. Any other Restriction counts as not served.
    pub served_restriction_ids: Vec<String>,
}

/// An open Nomination, with the names a member needs to read it. `GET /v1/nominations`
/// returns the open ones, sorted by Place name, then nominator name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Nomination {
    pub id: String,
    pub place_id: String,
    pub place_name: String,
    /// The member who made it; only they can withdraw it.
    pub nominator_id: String,
    pub nominator_name: String,
}

/// Body of `POST /v1/nominations`, which answers 201 with the new [`Nomination`]. The
/// nominator is always the signed-in member. `DELETE /v1/nominations/{nomination_id}`
/// withdraws a Nomination and answers 204 with no body.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreateNominationRequest {
    pub place_id: String,
}

/// Body of `POST /v1/places` (answers 201) and `PUT /v1/places/{place_id}` (answers 200),
/// both with the resulting [`Place`]. A Place needs a name and at least one Service.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaceInput {
    pub name: String,
    pub walk_minutes: u32,
    pub services: Vec<Service>,
    pub served_restriction_ids: Vec<String>,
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
    /// The member may not do this, for example change another member's Restrictions.
    Forbidden,
    /// The route names a record that does not exist.
    NotFound,
    /// The request clashes with existing data, for example a duplicate Restriction name.
    Conflict,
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
        "error_forbidden.json" => include_str!("../fixtures/error_forbidden.json"),
        "error_not_found.json" => include_str!("../fixtures/error_not_found.json"),
        "error_conflict.json" => include_str!("../fixtures/error_conflict.json"),
        "restrictions_response.json" => include_str!("../fixtures/restrictions_response.json"),
        "create_restriction_request.json" => {
            include_str!("../fixtures/create_restriction_request.json")
        }
        "restriction_response.json" => include_str!("../fixtures/restriction_response.json"),
        "member_restrictions.json" => include_str!("../fixtures/member_restrictions.json"),
        "place_input.json" => include_str!("../fixtures/place_input.json"),
        "place_response.json" => include_str!("../fixtures/place_response.json"),
        "places_response.json" => include_str!("../fixtures/places_response.json"),
        "create_nomination_request.json" => {
            include_str!("../fixtures/create_nomination_request.json")
        }
        "nomination_response.json" => include_str!("../fixtures/nomination_response.json"),
        "nominations_response.json" => include_str!("../fixtures/nominations_response.json"),
        "error_forbidden_nomination.json" => {
            include_str!("../fixtures/error_forbidden_nomination.json")
        }
        _ => panic!("no api fixture named {name}"),
    }
}
