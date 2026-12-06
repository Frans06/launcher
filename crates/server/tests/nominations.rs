mod support;

use std::collections::BTreeSet;

use luncher_api::{ErrorBody, ErrorCode, Nomination, fixture};
use luncher_core::nominations::{Nomination as CoreNomination, NominationId, NominationStatus};
use luncher_core::places::{Place, PlaceId, Service};
use luncher_server::application::Method;
use support::*;

fn seed_place(world: &World, id: &str, name: &str) {
    let services = BTreeSet::from([Service::DineIn]);
    let place = Place::new(PlaceId::new(id), name, 5, services, BTreeSet::new()).unwrap();
    world.places.places.borrow_mut().push(place);
}

fn world() -> World {
    let world = World::with_ada_and_bob();
    seed_place(&world, "place-green-bowl", "Green Bowl");
    seed_place(&world, "place-pizza-corner", "Pizza Corner");
    world
}

fn nominate(world: &World, token: &str, place_id: &str) -> Nomination {
    let body = format!(r#"{{"place_id":"{place_id}"}}"#);
    let response = world.call(Method::Post, "/v1/nominations", token, Some(&body));
    assert_eq!(response.status, 201, "{:?}", response.body);
    parse(&response)
}

fn listed(world: &World, token: &str) -> Vec<Nomination> {
    let response = world.call(Method::Get, "/v1/nominations", token, None);
    assert_eq!(response.status, 200);
    parse(&response)
}

fn stored_status(world: &World, id: &str) -> NominationStatus {
    world
        .places
        .nominations
        .borrow()
        .iter()
        .find(|nomination| nomination.id().as_str() == id)
        .map(CoreNomination::status)
        .unwrap()
}

#[test]
fn every_nomination_route_refuses_a_missing_or_bad_token() {
    let world = world();
    for (method, path) in [
        (Method::Get, "/v1/nominations"),
        (Method::Post, "/v1/nominations"),
        (Method::Delete, "/v1/nominations/nomination-1"),
    ] {
        assert_unauthorized(&world.send(request(method, path)));
        assert_unauthorized(&world.call(method, path, "bad-token", Some("{}")));
    }
}

#[test]
fn a_member_nominates_a_place_as_themselves() {
    let world = world();
    let token = world.ada_token();

    let response = world.call(
        Method::Post,
        "/v1/nominations",
        &token,
        Some(fixture("create_nomination_request.json")),
    );

    assert_eq!(response.status, 201);
    let nomination: Nomination = parse(&response);
    let expected: Nomination = parse_fixture("nomination_response.json");
    assert_eq!(
        nomination,
        Nomination {
            id: nomination.id.clone(),
            ..expected
        }
    );
    assert_eq!(listed(&world, &token), vec![nomination]);
}

#[test]
fn the_request_cannot_choose_another_nominator() {
    let world = world();
    let token = world.ada_token();
    let body = r#"{"place_id":"place-green-bowl","nominator_id":"member-2"}"#;

    let nomination: Nomination =
        parse(&world.call(Method::Post, "/v1/nominations", &token, Some(body)));

    assert_eq!(nomination.nominator_id, "member-1");
}

#[test]
fn open_nominations_are_listed_by_place_then_nominator() {
    let world = world();
    let ada = world.ada_token();
    let bob = world.bob_token();
    nominate(&world, &bob, "place-pizza-corner");
    nominate(&world, &bob, "place-green-bowl");
    nominate(&world, &ada, "place-green-bowl");

    let names: Vec<_> = listed(&world, &ada)
        .into_iter()
        .map(|n| (n.place_name, n.nominator_name))
        .collect();

    assert_eq!(
        names,
        [
            ("Green Bowl".to_owned(), "Ada".to_owned()),
            ("Green Bowl".to_owned(), "Bob".to_owned()),
            ("Pizza Corner".to_owned(), "Bob".to_owned()),
        ]
    );
}

#[test]
fn nominating_an_unknown_place_or_a_malformed_body_is_a_bad_request() {
    let world = world();
    let token = world.ada_token();
    for body in [r#"{"place_id":"place-nope"}"#, "{}", "not json"] {
        let response = world.call(Method::Post, "/v1/nominations", &token, Some(body));

        assert_eq!(response.status, 400, "{body}");
        assert_eq!(error_code(&response), ErrorCode::BadRequest);
    }
    assert!(world.places.nominations.borrow().is_empty());
}

#[test]
fn nominating_the_same_place_twice_while_open_is_a_conflict() {
    let world = world();
    let token = world.ada_token();
    nominate(&world, &token, "place-green-bowl");

    let again = world.call(
        Method::Post,
        "/v1/nominations",
        &token,
        Some(fixture("create_nomination_request.json")),
    );

    assert_eq!(again.status, 409);
    assert_eq!(error_code(&again), ErrorCode::Conflict);
    assert_eq!(listed(&world, &token).len(), 1);
}

#[test]
fn the_nominator_withdraws_their_nomination() {
    let world = world();
    let token = world.ada_token();
    let nomination = nominate(&world, &token, "place-green-bowl");

    let response = world.call(
        Method::Delete,
        &format!("/v1/nominations/{}", nomination.id),
        &token,
        None,
    );

    assert_eq!(response.status, 204);
    assert_eq!(response.body, None);
    assert!(listed(&world, &token).is_empty());
    assert_eq!(
        stored_status(&world, &nomination.id),
        NominationStatus::Withdrawn
    );
}

#[test]
fn a_place_can_be_nominated_again_after_a_withdrawal() {
    let world = world();
    let token = world.ada_token();
    let first = nominate(&world, &token, "place-green-bowl");
    world.call(
        Method::Delete,
        &format!("/v1/nominations/{}", first.id),
        &token,
        None,
    );

    let second = nominate(&world, &token, "place-green-bowl");

    assert_ne!(second.id, first.id);
}

#[test]
fn another_member_cannot_withdraw_a_nomination() {
    let world = world();
    let nomination = nominate(&world, &world.ada_token(), "place-green-bowl");

    let response = world.call(
        Method::Delete,
        &format!("/v1/nominations/{}", nomination.id),
        &world.bob_token(),
        None,
    );

    assert_eq!(response.status, 403);
    assert_eq!(
        parse::<ErrorBody>(&response),
        parse_fixture("error_forbidden_nomination.json")
    );
    assert_eq!(
        stored_status(&world, &nomination.id),
        NominationStatus::Open
    );
}

#[test]
fn withdrawing_an_unknown_or_closed_nomination_is_not_found() {
    let world = world();
    let token = world.ada_token();
    world
        .places
        .nominations
        .borrow_mut()
        .push(CoreNomination::from_parts(
            NominationId::new("nomination-won"),
            PlaceId::new("place-green-bowl"),
            "member-1",
            NominationStatus::Won,
        ));

    for path in [
        "/v1/nominations/nomination-nope",
        "/v1/nominations/nomination-won",
    ] {
        let response = world.call(Method::Delete, path, &token, None);

        assert_eq!(response.status, 404, "{path}");
        assert_eq!(error_code(&response), ErrorCode::NotFound);
    }
    assert_eq!(
        stored_status(&world, "nomination-won"),
        NominationStatus::Won
    );
}

#[test]
fn no_route_sets_a_nomination_to_won() {
    let world = world();
    let token = world.ada_token();
    let nomination = nominate(&world, &token, "place-green-bowl");
    let path = format!("/v1/nominations/{}", nomination.id);
    let won = r#"{"status":"won"}"#;

    for method in [Method::Put, Method::Post, Method::Get] {
        let response = world.call(method, &path, &token, Some(won));

        assert_eq!(response.status, 404, "{method:?}");
    }
    let response = world.call(Method::Put, "/v1/nominations", &token, Some(won));
    assert_eq!(response.status, 404);
    assert_eq!(
        stored_status(&world, &nomination.id),
        NominationStatus::Open
    );
}

#[test]
fn the_nomination_routes_answer_500_while_a_store_is_down() {
    let world = world();
    let token = world.ada_token();
    let nomination = nominate(&world, &token, "place-green-bowl");
    let withdraw = format!("/v1/nominations/{}", nomination.id);
    world.places.failing.set(true);
    for (method, path, body) in [
        (Method::Get, "/v1/nominations", None),
        (
            Method::Post,
            "/v1/nominations",
            Some(fixture("create_nomination_request.json")),
        ),
        (Method::Delete, withdraw.as_str(), None),
    ] {
        let response = world.call(method, path, &token, body);

        assert_eq!(response.status, 500, "{path}");
        assert_eq!(error_code(&response), ErrorCode::Internal);
    }
}
