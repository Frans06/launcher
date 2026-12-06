use std::collections::BTreeSet;

use luncher_core::places::{
    Place, PlaceError, PlaceId, Restriction, RestrictionError, RestrictionId, Service,
};

fn r(id: &str) -> RestrictionId {
    RestrictionId::new(id)
}

fn place(services: &[Service], served: &[&str]) -> Result<Place, PlaceError> {
    Place::new(
        PlaceId::new("place-1"),
        "Green Bowl",
        7,
        services.iter().copied().collect(),
        served.iter().map(|id| r(id)).collect(),
    )
}

#[test]
fn a_place_serves_only_the_restrictions_marked_on_it() {
    let green_bowl = place(&[Service::DineIn], &["vegetarian"]).unwrap();

    assert!(green_bowl.serves(&r("vegetarian")));
    assert!(!green_bowl.serves(&r("gluten-free")));
}

#[test]
fn a_newly_added_restriction_is_not_served_by_an_existing_place() {
    let green_bowl = place(&[Service::DineIn], &["vegetarian"]).unwrap();
    let new_restriction = Restriction::new(r("halal"), "Halal").unwrap();

    assert!(!green_bowl.serves(new_restriction.id()));
}

#[test]
fn a_place_serves_a_set_of_restrictions_only_when_it_serves_each_one() {
    let green_bowl = place(&[Service::DineIn], &["vegetarian", "vegan"]).unwrap();

    assert!(green_bowl.serves_all(&[r("vegetarian"), r("vegan")]));
    assert!(green_bowl.serves_all(&[]));
    assert!(!green_bowl.serves_all(&[r("vegetarian"), r("halal")]));
}

#[test]
fn a_place_must_offer_at_least_one_service() {
    assert_eq!(place(&[], &[]), Err(PlaceError::NoService));
}

#[test]
fn a_place_keeps_its_details_with_a_trimmed_name() {
    let green_bowl = Place::new(
        PlaceId::new("place-1"),
        "  Green Bowl ",
        0,
        BTreeSet::from([Service::Takeaway, Service::Delivery]),
        BTreeSet::new(),
    )
    .unwrap();

    assert_eq!(green_bowl.id(), &PlaceId::new("place-1"));
    assert_eq!(green_bowl.name(), "Green Bowl");
    assert_eq!(green_bowl.walk_minutes(), 0);
    assert!(green_bowl.offers(Service::Delivery));
    assert!(!green_bowl.offers(Service::DineIn));
}

#[test]
fn a_place_needs_a_name_and_a_walk_time_within_reach() {
    let named = |name: &str, minutes| {
        Place::new(
            PlaceId::new("p"),
            name,
            minutes,
            BTreeSet::from([Service::DineIn]),
            BTreeSet::new(),
        )
    };

    assert_eq!(named("  ", 5), Err(PlaceError::BlankName));
    assert!(named("Far", Place::MAX_WALK_MINUTES).is_ok());
    assert_eq!(
        named("Too far", Place::MAX_WALK_MINUTES + 1),
        Err(PlaceError::WalkTimeTooLong)
    );
}

#[test]
fn a_restriction_needs_a_name() {
    assert_eq!(
        Restriction::new(r("x"), " \t"),
        Err(RestrictionError::BlankName)
    );
    assert_eq!(Restriction::new(r("x"), " Vegan ").unwrap().name(), "Vegan");
}
