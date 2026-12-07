//! Every fixture deserializes into its wire type and serializes back to the same JSON.

use luncher_api::{
    BallotResponse, CreateNominationRequest, CreateRestrictionRequest, ErrorBody, ErrorCode,
    HealthResponse, LunchCommand, LunchEvent, LunchResponse, Member, MemberRestrictions,
    Nomination, Place, PlaceInput, Restriction, Service, SignInRequest, SignInResponse, fixture,
};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

fn round_trips<T: DeserializeOwned + Serialize>(name: &str) {
    let text = fixture(name);
    let value: T = serde_json::from_str(text).unwrap_or_else(|e| panic!("{name}: {e}"));
    let back = serde_json::to_value(&value).unwrap();
    let original: Value = serde_json::from_str(text).unwrap();
    assert_eq!(back, original, "{name} changed on round trip");
}

#[test]
fn health_response_round_trips() {
    round_trips::<HealthResponse>("health_response.json");
}

#[test]
fn sign_in_request_round_trips() {
    round_trips::<SignInRequest>("sign_in_request.json");
}

#[test]
fn sign_in_response_round_trips() {
    round_trips::<SignInResponse>("sign_in_response.json");
}

#[test]
fn me_response_round_trips() {
    round_trips::<Member>("me_response.json");
}

#[test]
fn invalid_credentials_error_round_trips() {
    round_trips::<ErrorBody>("error_invalid_credentials.json");
}

#[test]
fn unauthorized_error_round_trips() {
    round_trips::<ErrorBody>("error_unauthorized.json");
}

#[test]
fn an_error_code_from_a_newer_server_still_deserializes() {
    let body: ErrorBody =
        serde_json::from_str(r#"{"code":"maintenance","message":"Back soon."}"#).unwrap();
    assert_eq!(body.code, luncher_api::ErrorCode::Unknown);
    assert_eq!(body.message, "Back soon.");
}

#[test]
fn restriction_fixtures_round_trip() {
    round_trips::<Vec<Restriction>>("restrictions_response.json");
    round_trips::<CreateRestrictionRequest>("create_restriction_request.json");
    round_trips::<Restriction>("restriction_response.json");
    round_trips::<MemberRestrictions>("member_restrictions.json");
}

#[test]
fn place_fixtures_round_trip() {
    round_trips::<PlaceInput>("place_input.json");
    round_trips::<Place>("place_response.json");
    round_trips::<Vec<Place>>("places_response.json");
}

#[test]
fn new_error_fixtures_round_trip() {
    for (name, code) in [
        ("error_forbidden.json", ErrorCode::Forbidden),
        ("error_forbidden_nomination.json", ErrorCode::Forbidden),
        ("error_not_found.json", ErrorCode::NotFound),
        ("error_conflict.json", ErrorCode::Conflict),
        ("error_rate_limited.json", ErrorCode::RateLimited),
    ] {
        round_trips::<ErrorBody>(name);
        assert_eq!(
            serde_json::from_str::<ErrorBody>(fixture(name))
                .unwrap()
                .code,
            code
        );
    }
}

#[test]
fn every_service_has_a_snake_case_name() {
    let names =
        serde_json::to_value([Service::DineIn, Service::Takeaway, Service::Delivery]).unwrap();
    assert_eq!(
        names,
        serde_json::json!(["dine_in", "takeaway", "delivery"])
    );
}

#[test]
fn nomination_fixtures_round_trip() {
    round_trips::<CreateNominationRequest>("create_nomination_request.json");
    round_trips::<Nomination>("nomination_response.json");
    round_trips::<Vec<Nomination>>("nominations_response.json");
}

#[test]
fn lunch_fixtures_round_trip() {
    round_trips::<LunchResponse>("lunch_response.json");
    round_trips::<LunchResponse>("no_lunch_response.json");
    for name in [
        "command_start_lunch.json",
        "command_set_format.json",
        "command_join.json",
        "command_set_time_limit.json",
        "command_clear_time_limit.json",
        "command_cast_vote.json",
    ] {
        round_trips::<LunchCommand>(name);
    }
    round_trips::<LunchEvent>("event_lunch_started.json");
    round_trips::<LunchEvent>("event_lunch_changed.json");
    round_trips::<LunchEvent>("event_result.json");
    round_trips::<LunchEvent>("event_result_no_winner.json");
}

#[test]
fn an_event_type_from_a_newer_server_is_unknown() {
    let event: LunchEvent =
        serde_json::from_str(r#"{"type":"lunch_cancelled","reason":"rain"}"#).unwrap();
    assert_eq!(event, LunchEvent::Unknown);
}

#[test]
fn ballot_fixtures_round_trip() {
    round_trips::<BallotResponse>("ballot_response.json");
    round_trips::<BallotResponse>("empty_ballot_response.json");
}
