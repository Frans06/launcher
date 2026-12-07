mod support;

use luncher_api::{
    ErrorCode, Location, MemberRestrictions, Place, PlaceInput, Restriction, Service, fixture,
};
use luncher_core::places::{Restriction as CoreRestriction, RestrictionId};
use luncher_server::application::Method;
use support::*;

fn seed_restrictions(world: &World, names: &[(&str, &str)]) {
    let mut restrictions = world.places.restrictions.borrow_mut();
    for (id, name) in names {
        restrictions.push(CoreRestriction::new(RestrictionId::new(*id), name).unwrap());
    }
}

fn world_with_vegetarian() -> World {
    let world = World::with_ada_and_bob();
    seed_restrictions(&world, &[("restriction-vegetarian", "Vegetarian")]);
    world
}

#[test]
fn every_new_route_refuses_a_missing_or_bad_token() {
    let world = world_with_vegetarian();
    let routes = [
        (Method::Get, "/v1/restrictions"),
        (Method::Post, "/v1/restrictions"),
        (Method::Get, "/v1/members/member-1/restrictions"),
        (Method::Put, "/v1/members/member-1/restrictions"),
        (Method::Get, "/v1/places"),
        (Method::Post, "/v1/places"),
        (Method::Put, "/v1/places/place-1"),
    ];
    for (method, path) in routes {
        assert_unauthorized(&world.send(request(method, path)));
        assert_unauthorized(&world.call(method, path, "bad-token", Some("{}")));
    }
}

#[test]
fn a_member_adds_a_restriction_to_the_shared_list() {
    let world = World::with_ada();
    let token = world.ada_token();

    let created = world.call(
        Method::Post,
        "/v1/restrictions",
        &token,
        Some(fixture("create_restriction_request.json")),
    );

    assert_eq!(created.status, 201);
    let halal: Restriction = parse(&created);
    assert_eq!(halal.name, "Halal");
    let listed = world.call(Method::Get, "/v1/restrictions", &token, None);
    assert_eq!(listed.status, 200);
    assert_eq!(parse::<Vec<Restriction>>(&listed), vec![halal]);
}

#[test]
fn the_shared_list_is_sorted_by_name() {
    let world = World::with_ada();
    let token = world.ada_token();
    for name in ["Vegan", "gluten-free", "Halal"] {
        let body = format!(r#"{{"name":"{name}"}}"#);
        world.call(Method::Post, "/v1/restrictions", &token, Some(&body));
    }

    let listed: Vec<Restriction> =
        parse(&world.call(Method::Get, "/v1/restrictions", &token, None));

    let names: Vec<_> = listed.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(names, ["gluten-free", "Halal", "Vegan"]);
}

#[test]
fn a_restriction_name_that_exists_in_any_case_is_a_conflict() {
    let world = world_with_vegetarian();
    let token = world.ada_token();

    let response = world.call(
        Method::Post,
        "/v1/restrictions",
        &token,
        Some(r#"{"name":" vegetarian "}"#),
    );

    assert_eq!(response.status, 409);
    assert_eq!(error_code(&response), ErrorCode::Conflict);
    assert_eq!(world.places.restrictions.borrow().len(), 1);
}

#[test]
fn a_blank_or_malformed_restriction_is_a_bad_request() {
    let world = World::with_ada();
    let token = world.ada_token();
    for body in [r#"{"name":"  "}"#, "{}", "not json"] {
        let response = world.call(Method::Post, "/v1/restrictions", &token, Some(body));

        assert_eq!(response.status, 400, "{body}");
        assert_eq!(error_code(&response), ErrorCode::BadRequest);
    }
}

#[test]
fn a_member_sets_and_reads_their_own_restrictions() {
    let world = World::with_ada();
    seed_restrictions(
        &world,
        &[
            ("restriction-vegetarian", "Vegetarian"),
            ("restriction-gluten-free", "Gluten-free"),
        ],
    );
    let token = world.ada_token();
    let path = "/v1/members/member-1/restrictions";

    let empty = world.call(Method::Get, path, &token, None);
    assert_eq!(
        parse::<MemberRestrictions>(&empty).restriction_ids,
        Vec::<String>::new()
    );

    let set = world.call(
        Method::Put,
        path,
        &token,
        Some(fixture("member_restrictions.json")),
    );
    assert_eq!(set.status, 200);

    let mine: MemberRestrictions = parse(&world.call(Method::Get, path, &token, None));
    let mut expected: MemberRestrictions = parse_fixture("member_restrictions.json");
    expected.restriction_ids.sort();
    assert_eq!(mine, expected);
}

#[test]
fn setting_restrictions_drops_duplicates() {
    let world = world_with_vegetarian();
    let token = world.ada_token();
    let path = "/v1/members/member-1/restrictions";
    let body = r#"{"restriction_ids":["restriction-vegetarian","restriction-vegetarian"]}"#;

    let set: MemberRestrictions = parse(&world.call(Method::Put, path, &token, Some(body)));

    assert_eq!(set.restriction_ids, ["restriction-vegetarian"]);
}

#[test]
fn setting_an_unknown_restriction_is_a_bad_request() {
    let world = world_with_vegetarian();
    let token = world.ada_token();
    let body = r#"{"restriction_ids":["restriction-vegetarian","restriction-nope"]}"#;

    let response = world.call(
        Method::Put,
        "/v1/members/member-1/restrictions",
        &token,
        Some(body),
    );

    assert_eq!(response.status, 400);
    assert!(world.places.member_restrictions.borrow().is_empty());
}

#[test]
fn a_member_cannot_read_or_change_another_members_restrictions() {
    let world = world_with_vegetarian();
    let token = world.ada_token();
    let bobs = "/v1/members/member-2/restrictions";
    let body = r#"{"restriction_ids":["restriction-vegetarian"]}"#;

    let read = world.call(Method::Get, bobs, &token, None);
    let change = world.call(Method::Put, bobs, &token, Some(body));

    for response in [read, change] {
        assert_eq!(response.status, 403);
        assert_eq!(
            parse::<luncher_api::ErrorBody>(&response),
            parse_fixture("error_forbidden.json")
        );
    }
    assert!(world.places.member_restrictions.borrow().is_empty());
}

#[test]
fn a_member_adds_a_place() {
    let world = world_with_vegetarian();
    let token = world.ada_token();

    let created = world.call(
        Method::Post,
        "/v1/places",
        &token,
        Some(fixture("place_input.json")),
    );

    assert_eq!(created.status, 201);
    let place: Place = parse(&created);
    let input: PlaceInput = parse_fixture("place_input.json");
    assert!(!place.id.is_empty());
    assert_eq!(
        (
            place.name.as_str(),
            place.walk_minutes,
            &place.services,
            &place.served_restriction_ids
        ),
        (
            input.name.as_str(),
            input.walk_minutes,
            &input.services,
            &input.served_restriction_ids
        )
    );
    let listed: Vec<Place> = parse(&world.call(Method::Get, "/v1/places", &token, None));
    assert_eq!(listed, vec![place]);
}

#[test]
fn a_member_adds_a_place_with_a_location() {
    let world = world_with_vegetarian();
    let token = world.ada_token();

    let created = world.call(
        Method::Post,
        "/v1/places",
        &token,
        Some(fixture("place_input_with_location.json")),
    );

    assert_eq!(created.status, 201);
    let place: Place = parse(&created);
    let green_bowl = Location {
        lat: 43.6455,
        lng: -79.3951,
    };
    assert_eq!(place.location, Some(green_bowl));
    let listed: Vec<Place> = parse(&world.call(Method::Get, "/v1/places", &token, None));
    assert_eq!(listed, vec![place]);
}

#[test]
fn an_edit_moves_a_place_and_an_edit_without_a_location_clears_it() {
    let world = world_with_vegetarian();
    let token = world.ada_token();
    let created: Place = parse(&world.call(
        Method::Post,
        "/v1/places",
        &token,
        Some(fixture("place_input_with_location.json")),
    ));
    let path = format!("/v1/places/{}", created.id);
    let moved = r#"{"name":"Green Bowl","walk_minutes":7,"services":["dine_in"],"served_restriction_ids":[],"location":{"lat":-33.5,"lng":151.25}}"#;

    let edited: Place = parse(&world.call(Method::Put, &path, &token, Some(moved)));
    assert_eq!(
        edited.location,
        Some(Location {
            lat: -33.5,
            lng: 151.25
        })
    );

    for cleared in [
        r#"{"name":"Green Bowl","walk_minutes":7,"services":["dine_in"],"served_restriction_ids":[]}"#,
        r#"{"name":"Green Bowl","walk_minutes":7,"services":["dine_in"],"served_restriction_ids":[],"location":null}"#,
    ] {
        world.call(Method::Put, &path, &token, Some(moved));

        let edited = world.call(Method::Put, &path, &token, Some(cleared));

        assert_eq!(edited.status, 200, "{cleared}");
        assert_eq!(parse::<Place>(&edited).location, None, "{cleared}");
        let listed: Vec<Place> = parse(&world.call(Method::Get, "/v1/places", &token, None));
        assert_eq!(listed[0].location, None, "{cleared}");
    }
}

#[test]
fn a_location_out_of_range_is_refused() {
    let world = world_with_vegetarian();
    let token = world.ada_token();
    for (lat, lng) in [
        ("90.0001", "0"),
        ("-90.0001", "0"),
        ("0", "180.0001"),
        ("0", "-180.0001"),
    ] {
        let body = format!(
            r#"{{"name":"Edge","walk_minutes":7,"services":["dine_in"],"served_restriction_ids":[],"location":{{"lat":{lat},"lng":{lng}}}}}"#
        );

        let response = world.call(Method::Post, "/v1/places", &token, Some(&body));

        assert_eq!(response.status, 400, "{body}");
        assert_eq!(error_code(&response), ErrorCode::BadRequest, "{body}");
    }
    assert!(world.places.places.borrow().is_empty());
}

#[test]
fn a_location_on_the_range_edge_is_kept() {
    let world = world_with_vegetarian();
    let token = world.ada_token();
    for (lat, lng) in [(90.0, 180.0), (-90.0, -180.0)] {
        let body = format!(
            r#"{{"name":"Edge","walk_minutes":7,"services":["dine_in"],"served_restriction_ids":[],"location":{{"lat":{lat:?},"lng":{lng:?}}}}}"#
        );

        let response = world.call(Method::Post, "/v1/places", &token, Some(&body));

        assert_eq!(response.status, 201, "{body}");
        assert_eq!(
            parse::<Place>(&response).location,
            Some(Location { lat, lng })
        );
    }
}

#[test]
fn places_are_listed_by_name() {
    let world = world_with_vegetarian();
    let token = world.ada_token();
    for name in ["Pizza Corner", "green bowl", "Deli"] {
        let body = format!(
            r#"{{"name":"{name}","walk_minutes":3,"services":["delivery"],"served_restriction_ids":[]}}"#
        );
        assert_eq!(
            world
                .call(Method::Post, "/v1/places", &token, Some(&body))
                .status,
            201
        );
    }

    let listed: Vec<Place> = parse(&world.call(Method::Get, "/v1/places", &token, None));

    let names: Vec<_> = listed.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["Deli", "green bowl", "Pizza Corner"]);
}

#[test]
fn a_place_without_a_service_is_refused() {
    let world = world_with_vegetarian();
    let token = world.ada_token();
    let body =
        r#"{"name":"Green Bowl","walk_minutes":7,"services":[],"served_restriction_ids":[]}"#;

    let response = world.call(Method::Post, "/v1/places", &token, Some(body));

    assert_eq!(response.status, 400);
    assert_eq!(error_code(&response), ErrorCode::BadRequest);
    assert!(world.places.places.borrow().is_empty());
}

#[test]
fn a_place_with_an_unknown_restriction_blank_name_or_long_walk_is_refused() {
    let world = world_with_vegetarian();
    let token = world.ada_token();
    for body in [
        r#"{"name":"Green Bowl","walk_minutes":7,"services":["dine_in"],"served_restriction_ids":["restriction-nope"]}"#,
        r#"{"name":"  ","walk_minutes":7,"services":["dine_in"],"served_restriction_ids":[]}"#,
        r#"{"name":"Far","walk_minutes":121,"services":["dine_in"],"served_restriction_ids":[]}"#,
        r#"{"name":"Green Bowl"}"#,
    ] {
        let response = world.call(Method::Post, "/v1/places", &token, Some(body));

        assert_eq!(response.status, 400, "{body}");
    }
    assert!(world.places.places.borrow().is_empty());
}

#[test]
fn a_member_edits_a_place() {
    let world = world_with_vegetarian();
    let token = world.ada_token();
    let created: Place = parse(&world.call(
        Method::Post,
        "/v1/places",
        &token,
        Some(fixture("place_input.json")),
    ));
    let path = format!("/v1/places/{}", created.id);
    let edit = r#"{"name":"Green Bowl Express","walk_minutes":4,"services":["delivery"],"served_restriction_ids":[]}"#;

    let edited = world.call(Method::Put, &path, &token, Some(edit));

    assert_eq!(edited.status, 200);
    let expected = Place {
        id: created.id.clone(),
        name: "Green Bowl Express".to_owned(),
        walk_minutes: 4,
        services: vec![Service::Delivery],
        served_restriction_ids: vec![],
        location: None,
    };
    assert_eq!(parse::<Place>(&edited), expected);
    let listed: Vec<Place> = parse(&world.call(Method::Get, "/v1/places", &token, None));
    assert_eq!(listed, vec![expected]);
}

#[test]
fn editing_an_unknown_place_is_not_found() {
    let world = world_with_vegetarian();
    let token = world.ada_token();

    let response = world.call(
        Method::Put,
        "/v1/places/place-nope",
        &token,
        Some(fixture("place_input.json")),
    );

    assert_eq!(response.status, 404);
    assert_eq!(error_code(&response), ErrorCode::NotFound);
    assert!(world.places.places.borrow().is_empty());
}

#[test]
fn an_invalid_edit_leaves_the_place_unchanged() {
    let world = world_with_vegetarian();
    let token = world.ada_token();
    let created: Place = parse(&world.call(
        Method::Post,
        "/v1/places",
        &token,
        Some(fixture("place_input.json")),
    ));
    let edit =
        r#"{"name":"Green Bowl","walk_minutes":7,"services":[],"served_restriction_ids":[]}"#;

    let response = world.call(
        Method::Put,
        &format!("/v1/places/{}", created.id),
        &token,
        Some(edit),
    );

    assert_eq!(response.status, 400);
    let listed: Vec<Place> = parse(&world.call(Method::Get, "/v1/places", &token, None));
    assert_eq!(listed, vec![created]);
}

#[test]
fn a_body_over_64_kib_is_a_bad_request() {
    let world = world_with_vegetarian();
    let token = world.ada_token();
    let name = "x".repeat(64 * 1024);
    let body = format!(r#"{{"name":"{name}"}}"#);

    let response = world.call(Method::Post, "/v1/restrictions", &token, Some(&body));

    assert_eq!(response.status, 400);
}

#[test]
fn the_new_routes_answer_500_while_the_store_is_down() {
    let world = world_with_vegetarian();
    let token = world.ada_token();
    world.places.failing.set(true);
    for (method, path, body) in [
        (Method::Get, "/v1/restrictions", None),
        (
            Method::Post,
            "/v1/restrictions",
            Some(r#"{"name":"Halal"}"#),
        ),
        (Method::Get, "/v1/members/member-1/restrictions", None),
        (
            Method::Put,
            "/v1/members/member-1/restrictions",
            Some(r#"{"restriction_ids":[]}"#),
        ),
        (Method::Get, "/v1/places", None),
        (
            Method::Post,
            "/v1/places",
            Some(fixture("place_input.json")),
        ),
        (
            Method::Put,
            "/v1/places/place-1",
            Some(fixture("place_input.json")),
        ),
    ] {
        let response = world.call(method, path, &token, body);

        assert_eq!(response.status, 500, "{path}");
        assert_eq!(error_code(&response), ErrorCode::Internal);
    }
}

#[test]
fn a_members_restrictions_are_listed_sorted_by_id() {
    let world = world_with_vegetarian();
    world.places.member_restrictions.borrow_mut().push((
        "member-1".to_owned(),
        vec![
            RestrictionId::new("restriction-vegetarian"),
            RestrictionId::new("restriction-halal"),
        ],
    ));
    let token = world.ada_token();

    let mine: MemberRestrictions = parse(&world.call(
        Method::Get,
        "/v1/members/member-1/restrictions",
        &token,
        None,
    ));

    assert_eq!(
        mine.restriction_ids,
        ["restriction-halal", "restriction-vegetarian"]
    );
}
