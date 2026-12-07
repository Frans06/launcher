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
    /// Where the Place is; absent when nobody set it. A Place without a location stays on
    /// the list and the ballot.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<Location>,
}

/// A point on the map, in degrees: `lat` from -90 to 90, `lng` from -180 to 180.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Location {
    pub lat: f64,
    pub lng: f64,
}

/// JSON has no NaN, so every deserialized `Location` compares equal to itself.
impl Eq for Location {}

/// Body of `GET /v1/map-config`, for signed-in Team members.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MapConfigResponse {
    /// What the app needs to load the Google map; `null` when the server has no key or no
    /// map ID, and the app shows "map not available".
    pub google: Option<GoogleMapsAccess>,
    /// The office pin; `null` until an admin sets it with the `admin` CLI.
    pub office: Option<Location>,
}

/// A Maps JavaScript API key and the map ID that Advanced Markers need.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GoogleMapsAccess {
    pub api_key: String,
    pub map_id: String,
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

/// How the team eats: `eat_out` needs a dine-in Place, `order_in` a delivery or takeaway
/// Place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Format {
    EatOut,
    OrderIn,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LunchStatus {
    Open,
    /// Voting closed.
    Closed,
}

/// A Team member who joined the Lunch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Attendee {
    pub member_id: String,
    pub name: String,
    /// When the Attendee must be back, in milliseconds since the Unix epoch; `null` for none.
    pub time_limit_ms: Option<i64>,
}

/// A day's Lunch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lunch {
    /// The team's local calendar day, `YYYY-MM-DD`.
    pub date: String,
    pub format: Format,
    /// In milliseconds since the Unix epoch.
    pub departure_time_ms: i64,
    /// When voting closes, in milliseconds since the Unix epoch.
    pub voting_closes_at_ms: i64,
    pub started_by_id: String,
    pub started_by_name: String,
    /// True from the first Vote on; the Format can no longer change.
    pub format_locked: bool,
    pub status: LunchStatus,
    /// The winning Place once voting closed; `null` while open, and when closed with no
    /// winner.
    pub winner: Option<Place>,
    /// In the order they joined.
    pub attendees: Vec<Attendee>,
}

/// Body of `GET /v1/lunches/{date}` and of a successful
/// `POST /v1/lunches/{date}/commands`. `lunch` is `null` when nobody started one that day.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LunchResponse {
    pub lunch: Option<Lunch>,
}

/// Body of `POST /v1/lunches/{date}/commands`. The member is always the signed-in member.
/// A refused command answers 409 `conflict` (already started, Format locked, voting
/// closed), 404 `not_found` (no Lunch that day), 403 `forbidden` (not an Attendee) or 400
/// `bad_request` (a time not in the future, or a Time limit not after the Departure time).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum LunchCommand {
    StartLunch {
        format: Format,
        departure_time_ms: i64,
    },
    SetFormat {
        format: Format,
    },
    /// Joining again changes nothing.
    Join,
    SetTimeLimit {
        /// `null` clears the Time limit.
        time_limit_ms: Option<i64>,
    },
    /// Replaces the member's earlier Vote with every Place they approve. A first Vote makes
    /// the member an Attendee and locks the Format. Approvals of a Place that is not a
    /// Candidate are kept but not counted.
    CastVote {
        approved_place_ids: Vec<String>,
    },
}

/// A realtime message on the WebSocket `GET /v1/lunches/{date}/events`. Ignore an
/// `Unknown` event: a newer server may send types this app does not know.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum LunchEvent {
    LunchStarted {
        lunch: Lunch,
    },
    LunchChanged {
        lunch: Lunch,
    },
    /// Voting closed; `lunch.winner` is the winner, or `null` for no winner.
    Result {
        lunch: Lunch,
    },
    #[serde(other)]
    Unknown,
}

/// Where a Candidate comes from: an open Nomination, or the Recent winners used when no
/// Nomination is eligible.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CandidateSource {
    Nomination,
    RecentWinner,
}

/// An Attendee a Candidate cannot get back by their Time limit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FlaggedAttendee {
    pub member_id: String,
    pub name: String,
}

/// A Place on the ballot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Candidate {
    pub place: Place,
    pub source: CandidateSource,
    /// Empty when the Candidate gets every Attendee back in time. A flagged Candidate stays
    /// votable.
    pub flagged_for: Vec<FlaggedAttendee>,
    /// How many Votes approve this Candidate.
    pub approvals: u32,
}

/// Body of `GET /v1/lunches/{date}/ballot`, optionally `?max_walk_minutes=N` to hide
/// Candidates with a longer Walk time. Candidates are in rank order: unflagged first, then
/// flagged. Empty when no Place is eligible; 404 `not_found` when the day has no Lunch;
/// 409 `conflict` once voting closed (the Lunch's `winner` is the Result).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BallotResponse {
    pub candidates: Vec<Candidate>,
    /// The signed-in member's stored Vote, including Places the Walk time filter hides or
    /// that are no longer Candidates; empty before they vote. To change one approval, send
    /// this list with that Place added or removed.
    pub my_approved_place_ids: Vec<String>,
}

/// Body of `POST /v1/places` (answers 201) and `PUT /v1/places/{place_id}` (answers 200),
/// both with the resulting [`Place`]. A Place needs a name and at least one Service; a
/// location out of range answers 400 `bad_request`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaceInput {
    pub name: String,
    pub walk_minutes: u32,
    pub services: Vec<Service>,
    pub served_restriction_ids: Vec<String>,
    /// Absent or `null` stores no location: an edit sends the current location back to
    /// keep it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<Location>,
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
    /// Too many attempts in a short time; the client may retry later.
    RateLimited,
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
        "error_rate_limited.json" => include_str!("../fixtures/error_rate_limited.json"),
        "restrictions_response.json" => include_str!("../fixtures/restrictions_response.json"),
        "create_restriction_request.json" => {
            include_str!("../fixtures/create_restriction_request.json")
        }
        "restriction_response.json" => include_str!("../fixtures/restriction_response.json"),
        "member_restrictions.json" => include_str!("../fixtures/member_restrictions.json"),
        "place_input.json" => include_str!("../fixtures/place_input.json"),
        "place_response.json" => include_str!("../fixtures/place_response.json"),
        "places_response.json" => include_str!("../fixtures/places_response.json"),
        "place_input_with_location.json" => {
            include_str!("../fixtures/place_input_with_location.json")
        }
        "place_response_with_location.json" => {
            include_str!("../fixtures/place_response_with_location.json")
        }
        "map_config_configured.json" => include_str!("../fixtures/map_config_configured.json"),
        "map_config_configured_no_office.json" => {
            include_str!("../fixtures/map_config_configured_no_office.json")
        }
        "map_config_not_configured.json" => {
            include_str!("../fixtures/map_config_not_configured.json")
        }
        "map_config_not_configured_with_office.json" => {
            include_str!("../fixtures/map_config_not_configured_with_office.json")
        }
        "create_nomination_request.json" => {
            include_str!("../fixtures/create_nomination_request.json")
        }
        "nomination_response.json" => include_str!("../fixtures/nomination_response.json"),
        "nominations_response.json" => include_str!("../fixtures/nominations_response.json"),
        "error_forbidden_nomination.json" => {
            include_str!("../fixtures/error_forbidden_nomination.json")
        }
        "lunch_response.json" => include_str!("../fixtures/lunch_response.json"),
        "no_lunch_response.json" => include_str!("../fixtures/no_lunch_response.json"),
        "command_start_lunch.json" => include_str!("../fixtures/command_start_lunch.json"),
        "command_set_format.json" => include_str!("../fixtures/command_set_format.json"),
        "command_join.json" => include_str!("../fixtures/command_join.json"),
        "command_set_time_limit.json" => include_str!("../fixtures/command_set_time_limit.json"),
        "command_clear_time_limit.json" => {
            include_str!("../fixtures/command_clear_time_limit.json")
        }
        "command_cast_vote.json" => include_str!("../fixtures/command_cast_vote.json"),
        "event_result.json" => include_str!("../fixtures/event_result.json"),
        "event_result_no_winner.json" => include_str!("../fixtures/event_result_no_winner.json"),
        "event_lunch_started.json" => include_str!("../fixtures/event_lunch_started.json"),
        "event_lunch_changed.json" => include_str!("../fixtures/event_lunch_changed.json"),
        "ballot_response.json" => include_str!("../fixtures/ballot_response.json"),
        "empty_ballot_response.json" => include_str!("../fixtures/empty_ballot_response.json"),
        _ => panic!("no api fixture named {name}"),
    }
}
