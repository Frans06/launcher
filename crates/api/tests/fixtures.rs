//! Every fixture deserializes into its wire type and serializes back to the same JSON.

use luncher_api::{ErrorBody, HealthResponse, Member, SignInRequest, SignInResponse, fixture};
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
        serde_json::from_str(r#"{"code":"rate_limited","message":"Slow down."}"#).unwrap();
    assert_eq!(body.code, luncher_api::ErrorCode::Unknown);
    assert_eq!(body.message, "Slow down.");
}
