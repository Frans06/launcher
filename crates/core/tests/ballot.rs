use std::collections::{BTreeMap, BTreeSet};

use luncher_core::Timestamp;
use luncher_core::ballot::{
    Ballot, CandidateSource, Settings, Visit, build_ballot, filter_by_walk_time,
};
use luncher_core::lunch::{Attendee, Format, Lunch, LunchDate, LunchRecord, LunchStatus};
use luncher_core::nominations::{Nomination, NominationId};
use luncher_core::places::{Place, PlaceId, RestrictionId, Service};

const MINUTE: i64 = 60_000;
const DEPARTURE: i64 = 1_765_000_000_000;

fn at(minutes_after_departure: i64) -> Timestamp {
    Timestamp::from_unix_millis(DEPARTURE + minutes_after_departure * MINUTE)
}

fn place(id: &str, walk: u32, services: &[Service], served: &[&str]) -> Place {
    Place::new(
        PlaceId::new(id),
        id,
        walk,
        services.iter().copied().collect(),
        served.iter().map(|r| RestrictionId::new(*r)).collect(),
    )
    .unwrap()
}

fn lunch(format: Format, attendees: &[(&str, Option<i64>)]) -> Lunch {
    Lunch::restore(LunchRecord {
        date: LunchDate::parse("2026-12-05").unwrap(),
        format,
        departure_time: at(0),
        started_by: "member-1".to_owned(),
        format_locked: false,
        status: LunchStatus::Open,
        attendees: attendees
            .iter()
            .map(|(id, limit)| Attendee::new(*id, limit.map(at)))
            .collect(),

        votes: Vec::new(),
        result: None,
    })
}

fn nominated(places: &[&str]) -> Vec<Nomination> {
    places
        .iter()
        .enumerate()
        .map(|(i, place)| {
            Nomination::open(
                NominationId::new(format!("nomination-{i}")),
                PlaceId::new(*place),
                "member-1",
            )
        })
        .collect()
}

fn restrictions(of: &[(&str, &[&str])]) -> BTreeMap<String, BTreeSet<RestrictionId>> {
    of.iter()
        .map(|(member, ids)| {
            (
                (*member).to_owned(),
                ids.iter().map(|id| RestrictionId::new(*id)).collect(),
            )
        })
        .collect()
}

fn visit(place: &str, date: &str) -> Visit {
    Visit::new(PlaceId::new(place), LunchDate::parse(date).unwrap())
}

fn ids(ballot: &Ballot) -> Vec<&str> {
    ballot
        .candidates()
        .iter()
        .map(|candidate| candidate.place().id().as_str())
        .collect()
}

fn ballot(
    lunch: &Lunch,
    member_restrictions: &BTreeMap<String, BTreeSet<RestrictionId>>,
    places: &[Place],
    nominations: &[Nomination],
    visits: &[Visit],
) -> Ballot {
    build_ballot(
        lunch,
        member_restrictions,
        places,
        nominations,
        visits,
        &Settings::default(),
    )
}

#[test]
fn settings_default_to_the_confirmed_values() {
    let settings = Settings::default();

    assert_eq!(settings.recent_winners_count, 5);
    assert_eq!(settings.voting_close_lead_minutes, 10);
    assert_eq!(settings.eat_minutes, 30);
}

#[test]
fn only_places_that_serve_every_attendees_restrictions_are_candidates() {
    let places = [
        place("both", 5, &[Service::DineIn], &["vegan", "gluten-free"]),
        place("vegan-only", 5, &[Service::DineIn], &["vegan"]),
        place("none", 5, &[Service::DineIn], &[]),
    ];
    let lunch = lunch(Format::EatOut, &[("member-1", None), ("member-2", None)]);
    let rules = restrictions(&[("member-1", &["vegan"]), ("member-2", &["gluten-free"])]);

    let ballot = ballot(
        &lunch,
        &rules,
        &places,
        &nominated(&["both", "vegan-only", "none"]),
        &[],
    );

    assert_eq!(ids(&ballot), ["both"]);
}

#[test]
fn a_restriction_of_a_member_who_did_not_join_does_not_count() {
    let places = [place("none", 5, &[Service::DineIn], &[])];
    let lunch = lunch(Format::EatOut, &[("member-1", None)]);
    let rules = restrictions(&[("member-2", &["vegan"])]);

    assert_eq!(
        ids(&ballot(&lunch, &rules, &places, &nominated(&["none"]), &[])),
        ["none"]
    );
}

#[test]
fn eat_out_needs_dine_in_and_order_in_needs_delivery_or_takeaway() {
    let places = [
        place("dine", 5, &[Service::DineIn], &[]),
        place("delivery", 5, &[Service::Delivery], &[]),
        place("takeaway", 5, &[Service::Takeaway], &[]),
    ];
    let all = nominated(&["dine", "delivery", "takeaway"]);
    let none = restrictions(&[]);

    let eat_out = ballot(&lunch(Format::EatOut, &[]), &none, &places, &all, &[]);
    let order_in = ballot(&lunch(Format::OrderIn, &[]), &none, &places, &all, &[]);

    assert_eq!(ids(&eat_out), ["dine"]);
    assert_eq!(ids(&order_in), ["delivery", "takeaway"]);
}

#[test]
fn nominations_are_the_source_and_a_place_nominated_twice_appears_once() {
    let places = [place("a", 5, &[Service::DineIn], &[])];

    let ballot = ballot(
        &lunch(Format::EatOut, &[]),
        &restrictions(&[]),
        &places,
        &nominated(&["a", "a"]),
        &[],
    );

    assert_eq!(ids(&ballot), ["a"]);
    assert_eq!(ballot.candidates()[0].source(), CandidateSource::Nomination);
}

#[test]
fn without_an_eligible_nomination_the_ballot_is_the_most_recent_distinct_eligible_winners() {
    let places: Vec<Place> = ["p1", "p2", "p3", "p4", "p5", "p6", "far"]
        .iter()
        .map(|id| {
            let services: &[Service] = if *id == "far" {
                &[Service::Delivery]
            } else {
                &[Service::DineIn]
            };
            place(id, 5, services, &[])
        })
        .collect();
    let visits = [
        visit("p1", "2026-11-01"),
        visit("p2", "2026-11-02"),
        visit("p3", "2026-11-03"),
        visit("p1", "2026-11-04"),
        visit("far", "2026-11-05"),
        visit("p4", "2026-11-06"),
        visit("p5", "2026-11-07"),
        visit("p6", "2026-11-08"),
        visit("p6", "2026-11-09"),
    ];

    let ballot = ballot(
        &lunch(Format::EatOut, &[]),
        &restrictions(&[]),
        &places,
        &nominated(&["far"]),
        &visits,
    );

    assert_eq!(ballot.candidates().len(), 5);
    let mut chosen = ids(&ballot);
    chosen.sort();
    assert_eq!(chosen, ["p1", "p3", "p4", "p5", "p6"]);
    assert!(
        ballot
            .candidates()
            .iter()
            .all(|c| c.source() == CandidateSource::RecentWinner)
    );
}

#[test]
fn the_recent_winners_count_comes_from_settings() {
    let places = [
        place("p1", 5, &[Service::DineIn], &[]),
        place("p2", 5, &[Service::DineIn], &[]),
    ];
    let visits = [visit("p1", "2026-11-01"), visit("p2", "2026-11-02")];
    let settings = Settings {
        recent_winners_count: 1,
        ..Settings::default()
    };

    let ballot = build_ballot(
        &lunch(Format::EatOut, &[]),
        &restrictions(&[]),
        &places,
        &[],
        &visits,
        &settings,
    );

    assert_eq!(ids(&ballot), ["p2"]);
}

#[test]
fn with_nothing_eligible_the_ballot_is_empty() {
    let ballot = ballot(
        &lunch(Format::EatOut, &[]),
        &restrictions(&[]),
        &[],
        &[],
        &[],
    );

    assert!(ballot.is_empty());
}

#[test]
fn eat_out_flags_a_place_that_cannot_get_an_attendee_back() {
    // back at departure + 2 × walk + 30
    let places = [
        place("near", 10, &[Service::DineIn], &[]),
        place("far", 20, &[Service::DineIn], &[]),
    ];
    let lunch = lunch(
        Format::EatOut,
        &[("member-1", Some(55)), ("member-2", None)],
    );

    let ballot = ballot(
        &lunch,
        &restrictions(&[]),
        &places,
        &nominated(&["near", "far"]),
        &[],
    );

    assert_eq!(ids(&ballot), ["near", "far"]);
    assert!(ballot.candidates()[0].flagged_for().is_empty());
    assert_eq!(ballot.candidates()[1].flagged_for(), ["member-1"]);
}

#[test]
fn a_place_that_arrives_exactly_on_the_time_limit_is_not_flagged() {
    let places = [place("exact", 10, &[Service::DineIn], &[])];
    let lunch = lunch(Format::EatOut, &[("member-1", Some(50))]);

    let ballot = ballot(
        &lunch,
        &restrictions(&[]),
        &places,
        &nominated(&["exact"]),
        &[],
    );

    assert!(ballot.candidates()[0].flagged_for().is_empty());
}

#[test]
fn order_in_flags_delivery_by_eating_time_and_takeaway_only_by_the_walk_too() {
    let places = [
        place("delivery", 20, &[Service::Delivery, Service::Takeaway], &[]),
        place("takeaway", 20, &[Service::Takeaway], &[]),
    ];
    let limit_35 = lunch(Format::OrderIn, &[("member-1", Some(35))]);
    let limit_25 = lunch(Format::OrderIn, &[("member-1", Some(25))]);
    let all = nominated(&["delivery", "takeaway"]);

    let roomy = ballot(&limit_35, &restrictions(&[]), &places, &all, &[]);
    let tight = ballot(&limit_25, &restrictions(&[]), &places, &all, &[]);

    assert!(
        roomy.candidates()[0].flagged_for().is_empty(),
        "delivery: 30 ≤ 35"
    );
    assert_eq!(
        roomy.candidates()[1].flagged_for(),
        ["member-1"],
        "takeaway: 70 > 35"
    );
    assert_eq!(
        tight.candidates()[0].flagged_for(),
        ["member-1"],
        "delivery: 30 > 25"
    );
}

#[test]
fn flagged_candidates_rank_after_unflagged_ones_then_by_name() {
    let places = [
        place("a-far", 40, &[Service::DineIn], &[]),
        place("b-near", 5, &[Service::DineIn], &[]),
        place("C-near", 5, &[Service::DineIn], &[]),
    ];
    let lunch = lunch(Format::EatOut, &[("member-1", Some(60))]);

    let ballot = ballot(
        &lunch,
        &restrictions(&[]),
        &places,
        &nominated(&["a-far", "C-near", "b-near"]),
        &[],
    );

    assert_eq!(ids(&ballot), ["b-near", "C-near", "a-far"]);
    assert!(ballot.candidates()[2].is_flagged());
}

#[test]
fn the_walk_time_filter_hides_far_candidates_only() {
    let places = [
        place("near", 5, &[Service::DineIn], &[]),
        place("far", 15, &[Service::DineIn], &[]),
    ];
    let full = ballot(
        &lunch(Format::EatOut, &[]),
        &restrictions(&[]),
        &places,
        &nominated(&["near", "far"]),
        &[],
    );

    let filtered = filter_by_walk_time(&full, 10);

    assert_eq!(ids(&filtered), ["near"]);
    assert_eq!(ids(&filter_by_walk_time(&full, 15)), ["far", "near"]);
    assert_eq!(ids(&full), ["far", "near"]);
}
