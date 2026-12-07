mod support;

use std::collections::BTreeSet;

use luncher_api::{BallotResponse, CandidateSource, ErrorCode, FlaggedAttendee, fixture};
use luncher_core::ballot::{Settings, Visit};
use luncher_core::lunch::LunchDate;
use luncher_core::nominations::{Nomination, NominationId};
use luncher_core::places::{Place, PlaceId, Restriction, RestrictionId, Service};
use luncher_server::application::Method;
use support::*;

const MINUTE: i64 = 60_000;
const COMMANDS: &str = "/v1/lunches/2026-12-05/commands";
const BALLOT: &str = "/v1/lunches/2026-12-05/ballot";

fn add_place(world: &World, id: &str, walk: u32, services: &[Service], served: &[&str]) {
    let place = Place::new(
        PlaceId::new(id),
        id,
        walk,
        services.iter().copied().collect(),
        served
            .iter()
            .map(|r| RestrictionId::new(*r))
            .collect::<BTreeSet<_>>(),
    )
    .unwrap();
    world.places.places.borrow_mut().push(place);
}

fn nominate(world: &World, place: &str) {
    let mut nominations = world.places.nominations.borrow_mut();
    let id = NominationId::new(format!("nomination-{}", nominations.len()));
    nominations.push(Nomination::open(id, PlaceId::new(place), "member-1"));
}

fn world() -> World {
    let world = World::with_ada_and_bob();
    world.places.restrictions.borrow_mut().push(
        Restriction::new(RestrictionId::new("restriction-gluten-free"), "Gluten-free").unwrap(),
    );
    add_place(
        &world,
        "green-bowl",
        5,
        &[Service::DineIn],
        &["restriction-gluten-free"],
    );
    add_place(&world, "pizza", 5, &[Service::DineIn], &[]);
    add_place(&world, "delivery-only", 5, &[Service::Delivery], &[]);
    for place in ["green-bowl", "pizza", "delivery-only"] {
        nominate(&world, place);
    }
    world
}

fn start(world: &World, token: &str) {
    let body = format!(
        r#"{{"type":"start_lunch","format":"eat_out","departure_time_ms":{}}}"#,
        NOW_MS + 90 * MINUTE
    );
    assert_eq!(
        world
            .call(Method::Post, COMMANDS, token, Some(&body))
            .status,
        200
    );
}

fn ballot(world: &World, token: &str, path: &str) -> BallotResponse {
    let response = world.call(Method::Get, path, token, None);
    assert_eq!(response.status, 200, "{:?}", response.body);
    parse(&response)
}

fn names(ballot: &BallotResponse) -> Vec<&str> {
    ballot
        .candidates
        .iter()
        .map(|c| c.place.name.as_str())
        .collect()
}

#[test]
fn the_ballot_route_refuses_a_missing_or_bad_token() {
    let world = world();
    assert_unauthorized(&world.send(request(Method::Get, BALLOT)));
    assert_unauthorized(&world.call(Method::Get, BALLOT, "bad-token", None));
}

#[test]
fn a_day_without_a_lunch_has_no_ballot() {
    let world = world();

    let response = world.call(Method::Get, BALLOT, &world.ada_token(), None);

    assert_eq!(response.status, 404);
    assert_eq!(error_code(&response), ErrorCode::NotFound);
}

#[test]
fn the_ballot_holds_the_eligible_nominated_places_with_their_details() {
    let world = world();
    let token = world.ada_token();
    start(&world, &token);

    let ballot = ballot(&world, &token, BALLOT);

    assert_eq!(names(&ballot), ["green-bowl", "pizza"]);
    let first = &ballot.candidates[0];
    assert_eq!(first.source, CandidateSource::Nomination);
    assert_eq!(first.place.walk_minutes, 5);
    assert_eq!(first.place.services, [luncher_api::Service::DineIn]);
    assert!(first.flagged_for.is_empty());
}

#[test]
fn places_with_and_without_a_location_are_candidates_and_carry_it() {
    let world = world();
    let token = world.ada_token();
    let located = r#"{"name":"green-bowl","walk_minutes":5,"services":["dine_in"],"served_restriction_ids":["restriction-gluten-free"],"location":{"lat":43.6455,"lng":-79.3951}}"#;
    let edited = world.call(Method::Put, "/v1/places/green-bowl", &token, Some(located));
    assert_eq!(edited.status, 200, "{:?}", edited.body);
    start(&world, &token);

    let ballot = ballot(&world, &token, BALLOT);

    assert_eq!(names(&ballot), ["green-bowl", "pizza"]);
    assert_eq!(
        ballot.candidates[0].place.location,
        Some(luncher_api::Location {
            lat: 43.6455,
            lng: -79.3951
        })
    );
    assert_eq!(ballot.candidates[1].place.location, None);
}

#[test]
fn a_new_attendee_with_restrictions_changes_the_ballot_and_apps_hear_of_it() {
    let world = world();
    let ada = world.ada_token();
    let bob = world.bob_token();
    start(&world, &ada);
    world.places.member_restrictions.borrow_mut().push((
        "member-2".to_owned(),
        vec![RestrictionId::new("restriction-gluten-free")],
    ));
    let events_before = world.notifier.events.borrow().len();

    world.call(
        Method::Post,
        COMMANDS,
        &bob,
        Some(fixture("command_join.json")),
    );

    assert_eq!(names(&ballot(&world, &ada, BALLOT)), ["green-bowl"]);
    assert_eq!(world.notifier.events.borrow().len(), events_before + 1);
}

#[test]
fn without_an_eligible_nomination_recent_winners_fill_the_ballot() {
    let world = world();
    world.places.nominations.borrow_mut().clear();
    nominate(&world, "delivery-only");
    world.lunches.visits.borrow_mut().extend([
        Visit::new(
            PlaceId::new("pizza"),
            LunchDate::parse("2026-11-01").unwrap(),
        ),
        Visit::new(
            PlaceId::new("green-bowl"),
            LunchDate::parse("2026-11-02").unwrap(),
        ),
    ]);
    world.lunches.settings.set(Settings {
        recent_winners_count: 1,
        ..Settings::default()
    });
    let token = world.ada_token();
    start(&world, &token);

    let ballot = ballot(&world, &token, BALLOT);

    assert_eq!(names(&ballot), ["green-bowl"]);
    assert_eq!(ballot.candidates[0].source, CandidateSource::RecentWinner);
}

#[test]
fn an_empty_ballot_is_an_empty_list() {
    let world = world();
    world.places.nominations.borrow_mut().clear();
    let token = world.ada_token();
    start(&world, &token);

    assert_eq!(
        ballot(&world, &token, BALLOT),
        parse_fixture("empty_ballot_response.json")
    );
}

#[test]
fn a_candidate_that_cannot_get_an_attendee_back_names_them_and_ranks_last() {
    let world = world();
    add_place(&world, "far", 30, &[Service::DineIn], &[]);
    nominate(&world, "far");
    let ada = world.ada_token();
    let bob = world.bob_token();
    start(&world, &ada);
    world.call(
        Method::Post,
        COMMANDS,
        &bob,
        Some(fixture("command_join.json")),
    );
    let limit = NOW_MS + 90 * MINUTE + 60 * MINUTE;
    let set = format!(r#"{{"type":"set_time_limit","time_limit_ms":{limit}}}"#);
    world.call(Method::Post, COMMANDS, &bob, Some(&set));

    let ballot = ballot(&world, &ada, BALLOT);

    assert_eq!(names(&ballot), ["green-bowl", "pizza", "far"]);
    assert_eq!(
        ballot.candidates[2].flagged_for,
        [FlaggedAttendee {
            member_id: "member-2".to_owned(),
            name: "Bob".to_owned()
        }]
    );
}

#[test]
fn the_walk_time_filter_hides_far_candidates_without_changing_the_lunch() {
    let world = world();
    add_place(&world, "far", 30, &[Service::DineIn], &[]);
    nominate(&world, "far");
    let token = world.ada_token();
    start(&world, &token);
    let lunch_before = world.lunches.lunches.borrow().clone();

    let near = ballot(&world, &token, &format!("{BALLOT}?max_walk_minutes=10"));

    assert_eq!(names(&near), ["green-bowl", "pizza"]);
    assert_eq!(
        names(&ballot(&world, &token, BALLOT)),
        ["far", "green-bowl", "pizza"]
    );
    assert_eq!(*world.lunches.lunches.borrow(), lunch_before);
}

#[test]
fn a_bad_walk_time_filter_or_date_is_a_bad_request() {
    let world = world();
    let token = world.ada_token();
    start(&world, &token);
    for path in [
        format!("{BALLOT}?max_walk_minutes=far"),
        format!("{BALLOT}?max_walk_minutes=-1"),
        "/v1/lunches/2026-02-30/ballot".to_owned(),
    ] {
        let response = world.call(Method::Get, &path, &token, None);

        assert_eq!(response.status, 400, "{path}");
    }
}

#[test]
fn the_ballot_answers_500_while_a_store_is_down() {
    for down in ["lunches", "places"] {
        let world = world();
        let token = world.ada_token();
        start(&world, &token);
        match down {
            "lunches" => world.lunches.failing.set(true),
            _ => world.places.failing.set(true),
        }

        let response = world.call(Method::Get, BALLOT, &token, None);

        assert_eq!(response.status, 500, "{down}");
        assert_eq!(error_code(&response), ErrorCode::Internal);
    }
}
