mod support;

use luncher_api::{BallotResponse, ErrorCode, LunchEvent, LunchResponse};
use luncher_core::nominations::{Nomination, NominationId};
use luncher_core::places::{Place, PlaceId, Service};
use luncher_server::application::Method;
use support::*;

const MINUTE: i64 = 60_000;
const COMMANDS: &str = "/v1/lunches/2026-12-05/commands";
const BALLOT: &str = "/v1/lunches/2026-12-05/ballot";

fn add_place(world: &World, id: &str, walk: u32) {
    let place = Place::new(
        PlaceId::new(id),
        id,
        walk,
        [Service::DineIn].into_iter().collect(),
        Default::default(),
    )
    .unwrap();
    world.places.places.borrow_mut().push(place);
    let mut nominations = world.places.nominations.borrow_mut();
    let nomination_id = NominationId::new(format!("nomination-{id}"));
    nominations.push(Nomination::open(
        nomination_id,
        PlaceId::new(id),
        "member-1",
    ));
}

fn started_world() -> World {
    let world = World::with_ada_and_bob();
    add_place(&world, "green-bowl", 5);
    add_place(&world, "pizza", 20);
    let body = format!(
        r#"{{"type":"start_lunch","format":"eat_out","departure_time_ms":{}}}"#,
        NOW_MS + 90 * MINUTE
    );
    let token = world.ada_token();
    assert_eq!(
        world
            .call(Method::Post, COMMANDS, &token, Some(&body))
            .status,
        200
    );
    world
}

fn vote(world: &World, token: &str, place_ids: &[&str]) -> luncher_server::application::Response {
    let body = serde_json::json!({ "type": "cast_vote", "approved_place_ids": place_ids });
    world.call(Method::Post, COMMANDS, token, Some(&body.to_string()))
}

fn ballot(world: &World, token: &str, path: &str) -> BallotResponse {
    let response = world.call(Method::Get, path, token, None);
    assert_eq!(response.status, 200, "{:?}", response.body);
    parse(&response)
}

fn approvals(ballot: &BallotResponse) -> Vec<(&str, u32)> {
    ballot
        .candidates
        .iter()
        .map(|c| (c.place.id.as_str(), c.approvals))
        .collect()
}

#[test]
fn a_vote_makes_the_voter_an_attendee_locks_the_format_and_apps_hear_of_it() {
    let world = started_world();
    let bob = world.bob_token();

    let response = vote(&world, &bob, &["pizza"]);

    assert_eq!(response.status, 200, "{:?}", response.body);
    let lunch = parse::<LunchResponse>(&response).lunch.unwrap();
    assert!(lunch.format_locked);
    assert_eq!(lunch.attendees.len(), 1);
    assert_eq!(lunch.attendees[0].name, "Bob");
    let events = world.notifier.events.borrow();
    assert!(
        matches!(events.last(), Some(LunchEvent::LunchChanged { lunch: sent }) if *sent == lunch),
        "{events:?}"
    );
}

#[test]
fn the_ballot_counts_every_vote_and_shows_the_members_own_approvals() {
    let world = started_world();
    let (ada, bob) = (world.ada_token(), world.bob_token());
    assert_eq!(vote(&world, &ada, &["green-bowl", "pizza"]).status, 200);
    assert_eq!(vote(&world, &bob, &["pizza"]).status, 200);

    let seen_by_bob = ballot(&world, &bob, BALLOT);

    assert_eq!(approvals(&seen_by_bob), [("green-bowl", 1), ("pizza", 2)]);
    assert_eq!(seen_by_bob.my_approved_place_ids, ["pizza"]);
    let seen_by_ada = ballot(&world, &ada, BALLOT);
    assert_eq!(seen_by_ada.my_approved_place_ids, ["green-bowl", "pizza"]);
}

#[test]
fn a_new_vote_replaces_the_earlier_one() {
    let world = started_world();
    let bob = world.bob_token();
    assert_eq!(vote(&world, &bob, &["green-bowl", "pizza"]).status, 200);
    assert_eq!(vote(&world, &bob, &["green-bowl"]).status, 200);

    let ballot = ballot(&world, &bob, BALLOT);

    assert_eq!(approvals(&ballot), [("green-bowl", 1), ("pizza", 0)]);
}

#[test]
fn approvals_of_a_place_that_is_not_a_candidate_are_kept_but_not_counted() {
    let world = started_world();
    let bob = world.bob_token();
    assert_eq!(vote(&world, &bob, &["gone", "pizza"]).status, 200);

    let ballot = ballot(&world, &bob, BALLOT);

    assert_eq!(approvals(&ballot), [("green-bowl", 0), ("pizza", 1)]);
    assert_eq!(ballot.my_approved_place_ids, ["gone", "pizza"]);
}

#[test]
fn the_walk_time_filter_hides_candidates_but_keeps_the_members_approvals() {
    let world = started_world();
    let bob = world.bob_token();
    assert_eq!(vote(&world, &bob, &["green-bowl", "pizza"]).status, 200);

    let ballot = ballot(&world, &bob, &format!("{BALLOT}?max_walk_minutes=10"));

    assert_eq!(approvals(&ballot), [("green-bowl", 1)]);
    assert_eq!(ballot.my_approved_place_ids, ["green-bowl", "pizza"]);
}

#[test]
fn the_format_cannot_change_after_a_vote() {
    let world = started_world();
    let ada = world.ada_token();
    assert_eq!(vote(&world, &ada, &[]).status, 200);

    let body = r#"{"type":"set_format","format":"order_in"}"#;
    let response = world.call(Method::Post, COMMANDS, &ada, Some(body));

    assert_eq!(response.status, 409);
    assert_eq!(error_code(&response), ErrorCode::Conflict);
}

#[test]
fn a_vote_needs_a_lunch() {
    let world = World::with_ada_and_bob();

    let response = vote(&world, &world.bob_token(), &["pizza"]);

    assert_eq!(response.status, 404);
    assert_eq!(error_code(&response), ErrorCode::NotFound);
}

#[test]
fn the_same_vote_again_sends_no_event() {
    let world = started_world();
    let bob = world.bob_token();
    assert_eq!(vote(&world, &bob, &["pizza"]).status, 200);
    let before = world.notifier.events.borrow().len();

    assert_eq!(vote(&world, &bob, &["pizza"]).status, 200);

    assert_eq!(world.notifier.events.borrow().len(), before);
}
