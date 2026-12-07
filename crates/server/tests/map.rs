mod support;

use luncher_api::{GoogleMapsAccess, Location, MapConfigResponse};
use luncher_core::places::Location as CoreLocation;
use luncher_server::application::{MapConfig, Method};
use support::*;

const MAP_CONFIG: &str = "/v1/map-config";

fn configured() -> MapConfig {
    MapConfig {
        api_key: Some("test-maps-key".to_owned()),
        map_id: Some("luncher-map-id".to_owned()),
    }
}

fn map_config(world: &World) -> MapConfigResponse {
    let response = world.call(Method::Get, MAP_CONFIG, &world.ada_token(), None);
    assert_eq!(response.status, 200, "{:?}", response.body);
    parse(&response)
}

#[test]
fn map_config_refuses_a_missing_or_bad_token() {
    let world = World::with_ada_and_map(configured());

    assert_unauthorized(&world.send(request(Method::Get, MAP_CONFIG)));
    assert_unauthorized(&world.call(Method::Get, MAP_CONFIG, "bad-token", None));
}

#[test]
fn a_member_gets_the_key_and_map_id_when_both_are_set() {
    let world = World::with_ada_and_map(configured());

    assert_eq!(
        map_config(&world),
        MapConfigResponse {
            google: Some(GoogleMapsAccess {
                api_key: "test-maps-key".to_owned(),
                map_id: "luncher-map-id".to_owned(),
            }),
            office: None,
        }
    );
}

#[test]
fn a_missing_or_empty_key_or_map_id_is_not_configured() {
    let key = || Some("test-maps-key".to_owned());
    let id = || Some("luncher-map-id".to_owned());
    for (api_key, map_id) in [
        (None, id()),
        (key(), None),
        (None, None),
        (Some(String::new()), id()),
        (key(), Some(String::new())),
    ] {
        let world = World::with_ada_and_map(MapConfig {
            api_key: api_key.clone(),
            map_id: map_id.clone(),
        });

        assert_eq!(map_config(&world).google, None, "{api_key:?} {map_id:?}");
    }
}

#[test]
fn map_config_has_the_office_location_from_the_store() {
    for config in [configured(), MapConfig::default()] {
        let world = World::with_ada_and_map(config);
        world
            .places
            .office
            .set(Some(CoreLocation::new(43.6448, -79.3965).unwrap()));

        assert_eq!(
            map_config(&world).office,
            Some(Location {
                lat: 43.6448,
                lng: -79.3965
            })
        );
    }
}

#[test]
fn no_route_changes_the_office_location() {
    let world = World::with_ada_and_map(configured());
    let office = CoreLocation::new(43.6448, -79.3965).unwrap();
    world.places.office.set(Some(office));
    let token = world.ada_token();
    let body = r#"{"lat":1.0,"lng":2.0}"#;
    for method in [Method::Post, Method::Put, Method::Delete] {
        for path in [MAP_CONFIG, "/v1/map-config/office", "/v1/office"] {
            let response = world.call(method, path, &token, Some(body));

            assert_eq!(response.status, 404, "{method:?} {path}");
        }
    }
    assert_eq!(world.places.office.get(), Some(office));
}

#[test]
fn map_config_answers_500_while_the_store_is_down() {
    let world = World::with_ada_and_map(configured());
    let token = world.ada_token();
    world.places.failing.set(true);

    let response = world.call(Method::Get, MAP_CONFIG, &token, None);

    assert_eq!(response.status, 500);
}
