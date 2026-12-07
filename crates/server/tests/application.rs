mod support;

use luncher_api::{
    ErrorBody, ErrorCode, HealthResponse, HealthStatus, Member, SignInResponse, fixture,
};
use luncher_core::Timestamp;
use luncher_server::application::Method;
use support::*;

#[test]
fn health_answers_ok_with_the_injected_clock_time() {
    let response = World::at(NOW_MS).send(request(Method::Get, "/health"));

    assert_eq!(response.status, 200);
    let body: HealthResponse = parse(&response);
    assert_eq!(
        body,
        HealthResponse {
            status: HealthStatus::Ok,
            server_time_ms: NOW_MS
        }
    );
}

#[test]
fn unknown_path_is_not_found() {
    let response = World::at(0).send(request(Method::Get, "/nope"));

    assert_eq!(response.status, 404);
    assert_eq!(response.body, None);
}

#[test]
fn health_refuses_other_methods_as_not_found() {
    let response = World::at(0).send(request(Method::Other, "/health"));

    assert_eq!(response.status, 404);
}

#[test]
fn sign_in_with_correct_credentials_returns_a_90_day_session() {
    let body = World::with_ada().sign_in_as_ada();
    let shape: SignInResponse = parse_fixture("sign_in_response.json");

    assert_eq!(body.member, shape.member);
    assert_eq!(body.member, parse_fixture::<Member>("me_response.json"));
    assert_eq!(body.expires_at_ms, NOW_MS + 90 * DAY_MS);
    assert!(!body.token.is_empty());
}

#[test]
fn sign_in_with_a_wrong_password_is_refused_as_invalid_credentials() {
    let response = World::with_ada().sign_in(r#"{"email":"ada@example.test","password":"wrong"}"#);

    assert_eq!(response.status, 401);
    assert_eq!(
        parse::<ErrorBody>(&response),
        parse_fixture("error_invalid_credentials.json")
    );
}

#[test]
fn sign_in_with_an_unknown_email_answers_like_a_wrong_password() {
    let world = World::with_ada();
    let unknown = world.sign_in(&format!(
        r#"{{"email":"bob@example.test","password":"{ADA_PASSWORD}"}}"#
    ));
    let wrong = world.sign_in(r#"{"email":"ada@example.test","password":"wrong"}"#);

    assert_eq!(unknown, wrong);
}

#[test]
fn sign_in_ignores_email_case_and_surrounding_spaces() {
    let response = World::with_ada().sign_in(&format!(
        r#"{{"email":"  Ada@Example.TEST ","password":"{ADA_PASSWORD}"}}"#
    ));

    assert_eq!(response.status, 200);
}

#[test]
fn sign_in_does_not_trim_the_password() {
    let response = World::with_ada().sign_in(&format!(
        r#"{{"email":"ada@example.test","password":" {ADA_PASSWORD}"}}"#
    ));

    assert_eq!(response.status, 401);
}

#[test]
fn sign_in_with_a_malformed_body_is_a_bad_request() {
    let world = World::with_ada();
    for body in ["", "not json", r#"{"email":"ada@example.test"}"#] {
        let response = world.sign_in(body);

        assert_eq!(response.status, 400, "body {body:?}");
        assert_eq!(error_code(&response), ErrorCode::BadRequest);
    }
}

#[test]
fn sign_in_while_the_store_is_down_is_an_internal_error() {
    let world = World::with_ada();
    world.accounts.failing.set(true);

    let response = world.sign_in(fixture("sign_in_request.json"));

    assert_eq!(response.status, 500);
    assert_eq!(error_code(&response), ErrorCode::Internal);
}

#[test]
fn me_with_a_fresh_session_returns_the_signed_in_member() {
    let world = World::with_ada();
    let session = world.sign_in_as_ada();

    let response = world.me_with_token(&session.token);

    assert_eq!(response.status, 200);
    assert_eq!(parse::<Member>(&response), session.member);
}

#[test]
fn me_without_a_bearer_token_is_unauthorized() {
    let world = World::with_ada();
    let token = world.sign_in_as_ada().token;

    assert_unauthorized(&world.me(None));
    assert_unauthorized(&world.me(Some("")));
    assert_unauthorized(&world.me(Some(&token)));
    assert_unauthorized(&world.me(Some(&format!("Basic {token}"))));
}

#[test]
fn me_with_a_tampered_token_is_unauthorized() {
    let world = World::with_ada();
    let token = world.sign_in_as_ada().token;
    let (payload, signature) = token.split_once('.').unwrap();
    let mut forged_signature = signature.to_owned();
    let last = if forged_signature.ends_with('A') {
        "B"
    } else {
        "A"
    };
    forged_signature.replace_range(forged_signature.len() - 1.., last);

    assert_unauthorized(&world.me_with_token(&format!("{payload}.{forged_signature}")));
    assert_unauthorized(&world.me_with_token(&format!("{payload}x.{signature}")));
    assert_unauthorized(&world.me_with_token("garbage"));
}

#[test]
fn me_with_a_token_signed_by_another_key_is_unauthorized() {
    let world = World::with_ada();
    let (token, _) = luncher_server::session::issue(b"another key", "member-1", NOW_MS);

    assert_unauthorized(&world.me_with_token(&token));
}

#[test]
fn a_session_works_until_90_days_after_sign_in() {
    let world = World::with_ada();
    let token = world.sign_in_as_ada().token;

    world.now.set(NOW_MS + 90 * DAY_MS - 1);
    assert_eq!(world.me_with_token(&token).status, 200);

    world.now.set(NOW_MS + 90 * DAY_MS);
    assert_unauthorized(&world.me_with_token(&token));
}

#[test]
fn a_session_ends_when_its_account_is_removed() {
    let world = World::with_ada();
    let token = world.sign_in_as_ada().token;

    world.accounts.accounts.borrow_mut().clear();

    assert_unauthorized(&world.me_with_token(&token));
}

#[test]
fn a_session_ends_when_the_password_is_reset_after_it_was_issued() {
    let world = World::with_ada();
    let token = world.sign_in_as_ada().token;

    world.accounts.accounts.borrow_mut()[0].password_changed_at =
        Timestamp::from_unix_millis(NOW_MS);
    assert_eq!(world.me_with_token(&token).status, 200);

    world.accounts.accounts.borrow_mut()[0].password_changed_at =
        Timestamp::from_unix_millis(NOW_MS + 1);
    assert_unauthorized(&world.me_with_token(&token));
}

#[test]
fn me_while_the_store_is_down_is_an_internal_error() {
    let world = World::with_ada();
    let token = world.sign_in_as_ada().token;
    world.accounts.failing.set(true);

    let response = world.me_with_token(&token);

    assert_eq!(response.status, 500);
    assert_eq!(error_code(&response), ErrorCode::Internal);
}

#[test]
fn no_route_creates_an_account() {
    let world = World::with_ada();
    for (method, path) in [(Method::Post, "/v1/accounts"), (Method::Post, "/v1/me")] {
        let mut request = request(method, path);
        request.body =
            Some(r#"{"name":"Eve","email":"eve@example.test","password":"x"}"#.to_owned());

        assert_eq!(world.send(request).status, 404, "{path}");
    }
}

#[test]
fn health_answers_without_a_valid_session_key() {
    for key in [Vec::new(), vec![b'k'; 31]] {
        let response = World::with_key(NOW_MS, key).send(request(Method::Get, "/health"));

        assert_eq!(response.status, 200);
    }
}

#[test]
fn sign_in_and_me_without_a_valid_session_key_are_internal_errors() {
    for key in [Vec::new(), vec![b'k'; 31]] {
        let world = World::with_key(NOW_MS, key);
        world.accounts.accounts.borrow_mut().push(ada());

        let sign_in = world.sign_in(fixture("sign_in_request.json"));
        let me = world.me_with_token("anything");

        for response in [sign_in, me] {
            assert_eq!(response.status, 500);
            assert_eq!(error_code(&response), ErrorCode::Internal);
        }
    }
}

#[test]
fn a_32_byte_session_key_is_enough() {
    let world = World::with_key(NOW_MS, vec![b'k'; 32]);
    world.accounts.accounts.borrow_mut().push(ada());

    world.sign_in_as_ada();
}

#[test]
fn sign_in_refuses_a_body_over_4_kib() {
    let world = World::with_ada();
    let padded = |len: usize| {
        let prefix = r#"{"email":"ada@example.test","password":""#;
        let suffix = r#""}"#;
        format!(
            "{prefix}{}{suffix}",
            "x".repeat(len - prefix.len() - suffix.len())
        )
    };

    assert_eq!(world.sign_in(&padded(4096)).status, 401);

    let response = world.sign_in(&padded(4097));
    assert_eq!(response.status, 400);
    assert_eq!(error_code(&response), ErrorCode::BadRequest);
}

#[test]
fn sign_in_does_the_dummy_verify_only_for_an_unknown_email() {
    let world = World::with_ada();
    let calls = || world.passwords.verify_nothing_calls.get();

    world.sign_in(r#"{"email":"ada@example.test","password":"wrong"}"#);
    assert_eq!(calls(), 0);

    world.sign_in(r#"{"email":"bob@example.test","password":"wrong"}"#);
    assert_eq!(calls(), 1);
}

#[test]
fn a_sign_in_over_the_limit_is_refused_without_password_work() {
    let world = World::with_ada();
    world.sign_in_limiter.refusing.set(true);

    let known = world.sign_in(&format!(
        r#"{{"email":"ada@example.test","password":"{ADA_PASSWORD}"}}"#
    ));
    let unknown = world.sign_in(r#"{"email":"bob@example.test","password":"x"}"#);

    assert_eq!(known.status, 429);
    assert_eq!(
        parse::<ErrorBody>(&known),
        parse_fixture("error_rate_limited.json")
    );
    assert_eq!(unknown, known);
    assert_eq!(world.passwords.verify_nothing_calls.get(), 0);
}

#[test]
fn the_sign_in_limiter_counts_each_attempt_by_client_and_email() {
    let world = World::with_ada();

    world.sign_in_from(
        "203.0.113.7",
        r#"{"email":" Ada@Example.test ","password":"wrong"}"#,
    );

    assert_eq!(
        *world.sign_in_limiter.attempts.borrow(),
        [(
            Some("203.0.113.7".to_owned()),
            "ada@example.test".to_owned()
        )]
    );
}
