mod support;

use luncher_api::{ErrorCode, LunchEvent, LunchResponse};
use luncher_core::Timestamp;
use luncher_core::ballot::{Settings, Visit};
use luncher_core::lunch::LunchDate;
use luncher_core::nominations::{Nomination, NominationId, NominationStatus};
use luncher_core::places::{Place, PlaceId, Service};
use luncher_server::application::Method;
use support::*;

const MINUTE: i64 = 60_000;
const DATE: &str = "2026-12-05";
const LUNCH: &str = "/v1/lunches/2026-12-05";
const COMMANDS: &str = "/v1/lunches/2026-12-05/commands";
const DEPARTURE_MS: i64 = NOW_MS + 90 * MINUTE;

fn date() -> LunchDate {
    LunchDate::parse(DATE).unwrap()
}

fn block_on<T>(future: impl Future<Output = T>) -> T {
    pollster::block_on(future)
}

fn add_place(world: &World, id: &str, name: &str) {
    let place = Place::new(
        PlaceId::new(id),
        name,
        5,
        [Service::DineIn].into_iter().collect(),
        Default::default(),
    )
    .unwrap();
    world.places.places.borrow_mut().push(place);
    world.places.nominations.borrow_mut().push(Nomination::open(
        NominationId::new(format!("nomination-{id}")),
        PlaceId::new(id),
        "member-1",
    ));
}

fn started_world() -> World {
    let world = World::with_ada_and_bob();
    add_place(&world, "green-bowl", "Green Bowl");
    add_place(&world, "pizza", "Pizza");
    let body = format!(
        r#"{{"type":"start_lunch","format":"eat_out","departure_time_ms":{DEPARTURE_MS}}}"#
    );
    let response = world.call(Method::Post, COMMANDS, &world.ada_token(), Some(&body));
    assert_eq!(response.status, 200, "{:?}", response.body);
    world
}

fn vote(world: &World, token: &str, place_ids: &[&str]) -> luncher_server::application::Response {
    let body = serde_json::json!({ "type": "cast_vote", "approved_place_ids": place_ids });
    world.call(Method::Post, COMMANDS, token, Some(&body.to_string()))
}

fn close(world: &World) {
    block_on(world.app.close_voting(&date())).unwrap();
}

fn status_of(world: &World, nomination: &str) -> NominationStatus {
    world
        .places
        .nominations
        .borrow()
        .iter()
        .find(|n| n.id().as_str() == nomination)
        .unwrap()
        .status()
}

#[test]
fn closing_picks_the_winner_closes_its_nominations_records_the_visit_and_sends_the_result() {
    let world = started_world();
    let (ada, bob) = (world.ada_token(), world.bob_token());
    assert_eq!(vote(&world, &ada, &["green-bowl", "pizza"]).status, 200);
    assert_eq!(vote(&world, &bob, &["pizza"]).status, 200);

    close(&world);

    let lunch = parse::<LunchResponse>(&world.call(Method::Get, LUNCH, &ada, None))
        .lunch
        .unwrap();
    assert_eq!(lunch.status, luncher_api::LunchStatus::Closed);
    assert_eq!(lunch.winner.as_ref().unwrap().name, "Pizza");
    assert_eq!(status_of(&world, "nomination-pizza"), NominationStatus::Won);
    assert_eq!(
        status_of(&world, "nomination-green-bowl"),
        NominationStatus::Open
    );
    assert_eq!(
        *world.lunches.visits.borrow(),
        [Visit::new(PlaceId::new("pizza"), date())]
    );
    let events = world.notifier.events.borrow();
    assert_eq!(events.last(), Some(&LunchEvent::Result { lunch }));
}

#[test]
fn closing_with_no_approvals_gives_no_winner_and_changes_nothing_else() {
    let world = started_world();
    assert_eq!(vote(&world, &world.bob_token(), &[]).status, 200);

    close(&world);

    let events = world.notifier.events.borrow();
    let Some(LunchEvent::Result { lunch }) = events.last() else {
        panic!("{events:?}");
    };
    assert_eq!(lunch.status, luncher_api::LunchStatus::Closed);
    assert_eq!(lunch.winner, None);
    assert!(world.lunches.visits.borrow().is_empty());
    assert_eq!(
        status_of(&world, "nomination-pizza"),
        NominationStatus::Open
    );
    assert_eq!(
        status_of(&world, "nomination-green-bowl"),
        NominationStatus::Open
    );
}

#[test]
fn a_vote_after_close_is_refused() {
    let world = started_world();
    close(&world);

    let response = vote(&world, &world.bob_token(), &["pizza"]);

    assert_eq!(response.status, 409);
    assert_eq!(error_code(&response), ErrorCode::Conflict);
}

#[test]
fn closing_again_or_without_a_lunch_does_nothing() {
    let world = started_world();
    assert_eq!(vote(&world, &world.bob_token(), &["pizza"]).status, 200);
    close(&world);
    let events = world.notifier.events.borrow().len();

    close(&world);
    block_on(
        world
            .app
            .close_voting(&LunchDate::parse("2026-12-06").unwrap()),
    )
    .unwrap();

    assert_eq!(world.notifier.events.borrow().len(), events);
    assert_eq!(world.lunches.visits.borrow().len(), 1);
}

#[test]
fn a_store_failure_while_closing_sends_no_result() {
    let world = started_world();
    world.lunches.failing.set(true);

    assert!(block_on(world.app.close_voting(&date())).is_err());

    world.lunches.failing.set(false);
    let events = world.notifier.events.borrow();
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, LunchEvent::Result { .. }))
    );
}

#[test]
fn voting_closes_the_settings_lead_before_departure_while_the_lunch_is_open() {
    let world = started_world();
    world.lunches.settings.set(Settings {
        voting_close_lead_minutes: 15,
        ..Settings::default()
    });
    let expected = DEPARTURE_MS - 15 * MINUTE;

    let closes_at = block_on(world.app.voting_closes_at(&date())).unwrap();

    assert_eq!(closes_at, Some(Timestamp::from_unix_millis(expected)));
    let lunch = parse::<LunchResponse>(&world.call(Method::Get, LUNCH, &world.ada_token(), None))
        .lunch
        .unwrap();
    assert_eq!(lunch.voting_closes_at_ms, expected);
    assert_eq!(lunch.winner, None);

    close(&world);
    assert_eq!(block_on(world.app.voting_closes_at(&date())).unwrap(), None);
    let other_day = LunchDate::parse("2026-12-06").unwrap();
    assert_eq!(
        block_on(world.app.voting_closes_at(&other_day)).unwrap(),
        None
    );
}

#[test]
fn a_closed_lunch_has_no_ballot() {
    let world = started_world();
    assert_eq!(vote(&world, &world.bob_token(), &["pizza"]).status, 200);
    close(&world);

    let response = world.call(
        Method::Get,
        "/v1/lunches/2026-12-05/ballot",
        &world.bob_token(),
        None,
    );

    assert_eq!(response.status, 409);
    assert_eq!(error_code(&response), ErrorCode::Conflict);
}
