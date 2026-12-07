mod support;

use luncher_api::{ErrorCode, Format, Lunch, LunchEvent, LunchResponse, LunchStatus, fixture};
use luncher_server::application::Method;
use support::*;

const DATE: &str = "2026-12-05";
const MINUTE: i64 = 60_000;
const PATH: &str = "/v1/lunches/2026-12-05";
const COMMANDS: &str = "/v1/lunches/2026-12-05/commands";

fn start_body(departure_time_ms: i64) -> String {
    format!(
        r#"{{"type":"start_lunch","format":"eat_out","departure_time_ms":{departure_time_ms}}}"#
    )
}

fn command(world: &World, token: &str, body: &str) -> luncher_server::application::Response {
    world.call(Method::Post, COMMANDS, token, Some(body))
}

fn lunch_of(response: &luncher_server::application::Response) -> Lunch {
    assert_eq!(response.status, 200, "{:?}", response.body);
    parse::<LunchResponse>(response).lunch.expect("a Lunch")
}

fn started(world: &World, token: &str) -> Lunch {
    lunch_of(&command(world, token, &start_body(NOW_MS + 90 * MINUTE)))
}

#[test]
fn every_lunch_route_refuses_a_missing_or_bad_token() {
    let world = World::with_ada_and_bob();
    for (method, path) in [(Method::Get, PATH), (Method::Post, COMMANDS)] {
        assert_unauthorized(&world.send(request(method, path)));
        assert_unauthorized(&world.call(
            method,
            path,
            "bad-token",
            Some(fixture("command_join.json")),
        ));
    }
}

#[test]
fn no_lunch_exists_on_a_day_nobody_starts_one() {
    let world = World::with_ada_and_bob();

    let response = world.call(Method::Get, PATH, &world.ada_token(), None);

    assert_eq!(response.status, 200);
    assert_eq!(
        parse::<LunchResponse>(&response),
        parse_fixture("no_lunch_response.json")
    );
    assert!(world.lunches.lunches.borrow().is_empty());
    assert!(world.notifier.events.borrow().is_empty());
}

#[test]
fn a_member_starts_todays_lunch_and_connected_apps_hear_of_it() {
    let world = World::with_ada_and_bob();
    let token = world.ada_token();

    let lunch = started(&world, &token);

    assert_eq!(
        lunch,
        Lunch {
            date: DATE.to_owned(),
            format: Format::EatOut,
            departure_time_ms: NOW_MS + 90 * MINUTE,
            voting_closes_at_ms: NOW_MS + 80 * MINUTE,
            started_by_id: "member-1".to_owned(),
            started_by_name: "Ada".to_owned(),
            format_locked: false,
            status: LunchStatus::Open,
            winner: None,
            attendees: vec![],
        }
    );
    assert_eq!(
        *world.notifier.events.borrow(),
        [LunchEvent::LunchStarted {
            lunch: lunch.clone()
        }]
    );
    let read = world.call(Method::Get, PATH, &world.bob_token(), None);
    assert_eq!(lunch_of(&read), lunch);
}

#[test]
fn a_second_start_on_the_same_date_is_refused() {
    let world = World::with_ada_and_bob();
    let first = started(&world, &world.ada_token());

    let second = command(
        &world,
        &world.bob_token(),
        &start_body(NOW_MS + 60 * MINUTE),
    );

    assert_eq!(second.status, 409);
    assert_eq!(error_code(&second), ErrorCode::Conflict);
    assert_eq!(world.notifier.events.borrow().len(), 1);
    let read = world.call(Method::Get, PATH, &world.ada_token(), None);
    assert_eq!(lunch_of(&read), first);
}

#[test]
fn the_store_refuses_a_second_lunch_for_a_date_it_already_holds() {
    let world = World::with_ada_and_bob();
    world
        .lunches
        .lunches
        .borrow_mut()
        .push(luncher_core::lunch::Lunch::restore(world_lunch_record()));
    world.lunches.hidden_on_read.set(true);

    let response = command(
        &world,
        &world.ada_token(),
        &start_body(NOW_MS + 90 * MINUTE),
    );

    assert_eq!(response.status, 409);
    assert_eq!(error_code(&response), ErrorCode::Conflict);
    assert!(world.notifier.events.borrow().is_empty());
}

fn world_lunch_record() -> luncher_core::lunch::LunchRecord {
    luncher_core::lunch::LunchRecord {
        date: luncher_core::lunch::LunchDate::parse(DATE).unwrap(),
        format: luncher_core::lunch::Format::OrderIn,
        departure_time: luncher_core::Timestamp::from_unix_millis(NOW_MS + 30 * MINUTE),
        started_by: "member-2".to_owned(),
        format_locked: false,
        status: luncher_core::lunch::LunchStatus::Open,
        attendees: vec![],
        votes: vec![],
        result: None,
    }
}

#[test]
fn a_start_inside_the_voting_close_lead_is_a_bad_request() {
    let world = World::with_ada_and_bob();

    for departure in [NOW_MS, NOW_MS + 10 * MINUTE] {
        let response = command(&world, &world.ada_token(), &start_body(departure));

        assert_eq!(response.status, 400);
        assert_eq!(error_code(&response), ErrorCode::BadRequest);
        assert_eq!(
            parse::<luncher_api::ErrorBody>(&response).message,
            "Voting would already be closed. Choose a Departure time more than 10 minutes away."
        );
    }
    assert!(world.lunches.lunches.borrow().is_empty());
}

#[test]
fn a_start_just_outside_the_voting_close_lead_is_accepted() {
    let world = World::with_ada_and_bob();

    let response = command(
        &world,
        &world.ada_token(),
        &start_body(NOW_MS + 11 * MINUTE),
    );

    assert_eq!(response.status, 200);
}

#[test]
fn members_join_and_see_each_other_with_names() {
    let world = World::with_ada_and_bob();
    let ada = world.ada_token();
    let bob = world.bob_token();
    started(&world, &ada);

    command(&world, &bob, fixture("command_join.json"));
    let lunch = lunch_of(&command(&world, &ada, fixture("command_join.json")));

    let attendees: Vec<_> = lunch
        .attendees
        .iter()
        .map(|a| (a.member_id.as_str(), a.name.as_str(), a.time_limit_ms))
        .collect();
    assert_eq!(
        attendees,
        [("member-2", "Bob", None), ("member-1", "Ada", None)]
    );
    let events = world.notifier.events.borrow();
    assert_eq!(events.len(), 3);
    assert_eq!(
        events[2],
        LunchEvent::LunchChanged {
            lunch: lunch.clone()
        }
    );
}

#[test]
fn an_attendee_sets_their_own_time_limit() {
    let world = World::with_ada_and_bob();
    let token = world.ada_token();
    started(&world, &token);
    command(&world, &token, fixture("command_join.json"));
    let limit = NOW_MS + 150 * MINUTE;

    let lunch = lunch_of(&command(
        &world,
        &token,
        &format!(r#"{{"type":"set_time_limit","time_limit_ms":{limit}}}"#),
    ));

    assert_eq!(lunch.attendees[0].time_limit_ms, Some(limit));
    let cleared = lunch_of(&command(
        &world,
        &token,
        fixture("command_clear_time_limit.json"),
    ));
    assert_eq!(cleared.attendees[0].time_limit_ms, None);
}

#[test]
fn a_time_limit_without_joining_is_forbidden_and_one_before_departure_is_a_bad_request() {
    let world = World::with_ada_and_bob();
    let token = world.ada_token();
    started(&world, &token);
    let at = |ms: i64| format!(r#"{{"type":"set_time_limit","time_limit_ms":{ms}}}"#);

    let stranger = command(&world, &token, &at(NOW_MS + 150 * MINUTE));
    assert_eq!(stranger.status, 403);
    assert_eq!(error_code(&stranger), ErrorCode::Forbidden);

    command(&world, &token, fixture("command_join.json"));
    let early = command(&world, &token, &at(NOW_MS + 60 * MINUTE));
    assert_eq!(early.status, 400);
}

#[test]
fn any_member_changes_the_format() {
    let world = World::with_ada_and_bob();
    started(&world, &world.ada_token());

    let lunch = lunch_of(&command(
        &world,
        &world.bob_token(),
        fixture("command_set_format.json"),
    ));

    assert_eq!(lunch.format, Format::OrderIn);
}

#[test]
fn a_locked_format_and_a_closed_lunch_are_conflicts() {
    for (locked, status) in [
        (true, luncher_core::lunch::LunchStatus::Open),
        (false, luncher_core::lunch::LunchStatus::Closed),
    ] {
        let world = World::with_ada_and_bob();
        world
            .lunches
            .lunches
            .borrow_mut()
            .push(luncher_core::lunch::Lunch::restore(
                luncher_core::lunch::LunchRecord {
                    format_locked: locked,
                    status,
                    ..world_lunch_record()
                },
            ));

        let response = command(
            &world,
            &world.ada_token(),
            fixture("command_set_format.json"),
        );

        assert_eq!(response.status, 409, "{locked} {status:?}");
        assert_eq!(error_code(&response), ErrorCode::Conflict);
    }
}

#[test]
fn a_command_before_anyone_starts_the_lunch_is_not_found() {
    let world = World::with_ada_and_bob();

    let response = command(&world, &world.ada_token(), fixture("command_join.json"));

    assert_eq!(response.status, 404);
    assert_eq!(error_code(&response), ErrorCode::NotFound);
    assert!(world.lunches.lunches.borrow().is_empty());
}

#[test]
fn a_bad_date_or_body_is_a_bad_request() {
    let world = World::with_ada_and_bob();
    let token = world.ada_token();
    for (path, body) in [
        (
            "/v1/lunches/2026-02-30/commands",
            fixture("command_join.json"),
        ),
        ("/v1/lunches/today/commands", fixture("command_join.json")),
        (COMMANDS, r#"{"type":"cast_vote"}"#),
        (COMMANDS, "not json"),
    ] {
        let response = world.call(Method::Post, path, &token, Some(body));

        assert_eq!(response.status, 400, "{path} {body}");
    }
    let bad_date = world.call(Method::Get, "/v1/lunches/2026-13-01", &token, None);
    assert_eq!(bad_date.status, 400);
}

#[test]
fn no_route_writes_lunch_or_attendance_data_except_through_commands() {
    let world = World::with_ada_and_bob();
    let token = world.ada_token();
    let lunch = fixture("lunch_response.json");
    for (method, path) in [
        (Method::Put, PATH),
        (Method::Post, PATH),
        (Method::Delete, PATH),
        (Method::Put, COMMANDS),
        (Method::Post, "/v1/lunches"),
        (Method::Put, "/v1/lunches/2026-12-05/attendees"),
        (Method::Post, "/v1/lunches/2026-12-05/attendees/member-1"),
    ] {
        let response = world.call(method, path, &token, Some(lunch));

        assert_eq!(response.status, 404, "{method:?} {path}");
    }
    assert!(world.lunches.lunches.borrow().is_empty());
}

#[test]
fn the_lunch_routes_answer_500_while_the_store_is_down() {
    let world = World::with_ada_and_bob();
    let token = world.ada_token();
    world.lunches.failing.set(true);
    for (method, path, body) in [
        (Method::Get, PATH, None),
        (
            Method::Post,
            COMMANDS,
            Some(fixture("command_start_lunch.json")),
        ),
    ] {
        let response = world.call(method, path, &token, body);

        assert_eq!(response.status, 500, "{path}");
        assert_eq!(error_code(&response), ErrorCode::Internal);
    }
    assert!(world.notifier.events.borrow().is_empty());
}

#[test]
fn a_command_that_changes_nothing_sends_no_event() {
    let world = World::with_ada_and_bob();
    let token = world.ada_token();
    started(&world, &token);
    let joined = lunch_of(&command(&world, &token, fixture("command_join.json")));
    let events_before = world.notifier.events.borrow().len();

    let again = lunch_of(&command(&world, &token, fixture("command_join.json")));
    let same_format = lunch_of(&command(
        &world,
        &token,
        r#"{"type":"set_format","format":"eat_out"}"#,
    ));

    assert_eq!(again, joined);
    assert_eq!(same_format, joined);
    assert_eq!(world.notifier.events.borrow().len(), events_before);
}
