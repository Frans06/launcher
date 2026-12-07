//! Every fixture deserializes into its wire type and serializes back to the same JSON.

use luncher_api::{
    BallotResponse, CreateNominationRequest, CreateRestrictionRequest, ErrorBody, ErrorCode,
    GoogleMapsAccess, HealthResponse, Location, LunchCommand, LunchEvent, LunchResponse,
    MapConfigResponse, Member, MemberRestrictions, Nomination, Place, PlaceInput, Restriction,
    Service, SignInRequest, SignInResponse, fixture,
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

fn parsed<T: DeserializeOwned>(name: &str) -> T {
    serde_json::from_str(fixture(name)).unwrap()
}

const GREEN_BOWL: Location = Location {
    lat: 43.6455,
    lng: -79.3951,
};

const OFFICE: Location = Location {
    lat: 43.6448,
    lng: -79.3965,
};

#[test]
fn a_place_with_a_location_round_trips() {
    round_trips::<PlaceInput>("place_input_with_location.json");
    round_trips::<Place>("place_response_with_location.json");
    assert_eq!(
        parsed::<PlaceInput>("place_input_with_location.json").location,
        Some(GREEN_BOWL)
    );
    assert_eq!(
        parsed::<Place>("place_response_with_location.json").location,
        Some(GREEN_BOWL)
    );
}

#[test]
fn a_place_from_an_earlier_release_has_no_location() {
    assert_eq!(parsed::<Place>("place_response.json").location, None);
    assert_eq!(parsed::<PlaceInput>("place_input.json").location, None);
}

#[test]
fn map_config_fixtures_round_trip() {
    let access = GoogleMapsAccess {
        api_key: "test-maps-key".to_owned(),
        map_id: "luncher-map-id".to_owned(),
    };
    for (name, google, office) in [
        (
            "map_config_configured.json",
            Some(access.clone()),
            Some(OFFICE),
        ),
        ("map_config_configured_no_office.json", Some(access), None),
        ("map_config_not_configured.json", None, None),
        (
            "map_config_not_configured_with_office.json",
            None,
            Some(OFFICE),
        ),
    ] {
        round_trips::<MapConfigResponse>(name);
        assert_eq!(
            parsed::<MapConfigResponse>(name),
            MapConfigResponse { google, office },
            "{name}"
        );
    }
}
