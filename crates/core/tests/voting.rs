use std::collections::{BTreeMap, BTreeSet};

use luncher_core::Timestamp;
use luncher_core::ballot::{Ballot, Settings, build_ballot};
use luncher_core::lunch::{
    Command, DomainError, Format, Lunch, LunchDate, LunchRecord, LunchStatus, Vote, apply_command,
};
use luncher_core::nominations::{Nomination, NominationId};
use luncher_core::places::{Place, PlaceId, RestrictionId, Service};
use luncher_core::voting::approval_counts;

const MINUTE: i64 = 60_000;
const NOW: i64 = 1_765_000_000_000;

fn now() -> Timestamp {
    Timestamp::from_unix_millis(NOW)
}

fn ids(of: &[&str]) -> BTreeSet<PlaceId> {
    of.iter().map(|id| PlaceId::new(*id)).collect()
}

fn started(format: Format) -> Lunch {
    let start = Command::StartLunch {
        date: LunchDate::parse("2026-12-05").unwrap(),
        format,
        departure_time: Timestamp::from_unix_millis(NOW + 90 * MINUTE),
        voting_closes_at: Timestamp::from_unix_millis(NOW + 80 * MINUTE),
        started_by: "member-1".to_owned(),
    };
    apply_command(None, start, now()).unwrap()
}

fn vote(lunch: &Lunch, member: &str, approved: &[&str]) -> Lunch {
    let command = Command::CastVote {
        member_id: member.to_owned(),
        approved_place_ids: ids(approved),
    };
    apply_command(Some(lunch), command, now()).unwrap()
}

fn join(lunch: &Lunch, member: &str) -> Lunch {
    let command = Command::Join {
        member_id: member.to_owned(),
    };
    apply_command(Some(lunch), command, now()).unwrap()
}

fn place(id: &str, services: &[Service], served: &[&str]) -> Place {
    Place::new(
        PlaceId::new(id),
        id,
        5,
        services.iter().copied().collect(),
        served.iter().map(|r| RestrictionId::new(*r)).collect(),
    )
    .unwrap()
}

fn nominations(places: &[&str]) -> Vec<Nomination> {
    places
        .iter()
        .enumerate()
        .map(|(i, id)| {
            Nomination::open(
                NominationId::new(format!("n{i}")),
                PlaceId::new(*id),
                "member-1",
            )
        })
        .collect()
}

fn ballot_of(
    lunch: &Lunch,
    restrictions: &BTreeMap<String, BTreeSet<RestrictionId>>,
    places: &[Place],
    open: &[Nomination],
) -> Ballot {
    build_ballot(lunch, restrictions, places, open, &[], &Settings::default())
}

fn counts(lunch: &Lunch, ballot: &Ballot) -> Vec<(String, u32)> {
    approval_counts(lunch, ballot)
        .into_iter()
        .map(|(id, count)| (id.as_str().to_owned(), count))
        .collect()
}

fn both_places() -> Vec<Place> {
    vec![
        place("a", &[Service::DineIn], &["vegan"]),
        place("b", &[Service::DineIn, Service::Delivery], &[]),
    ]
}

#[test]
fn a_vote_records_the_approvals_and_replaces_the_earlier_vote() {
    let lunch = join(&started(Format::EatOut), "member-1");

    let first = vote(&lunch, "member-1", &["a", "b"]);
    let second = vote(&first, "member-1", &["b"]);

    assert_eq!(second.votes(), [Vote::new("member-1", ids(&["b"]))]);
    assert_eq!(second.vote_of("member-1").unwrap().approved(), &ids(&["b"]));
}

#[test]
fn a_first_vote_makes_the_voter_an_attendee_once() {
    let lunch = vote(&started(Format::EatOut), "member-2", &["a"]);
    let again = vote(&lunch, "member-2", &["b"]);

    assert!(again.is_attendee("member-2"));
    assert_eq!(again.attendees().len(), 1);
}

#[test]
fn the_first_vote_locks_the_format() {
    let lunch = vote(&started(Format::EatOut), "member-1", &[]);

    assert!(lunch.format_locked());
    let change = Command::SetFormat {
        format: Format::OrderIn,
    };
    assert_eq!(
        apply_command(Some(&lunch), change, now()),
        Err(DomainError::FormatLocked)
    );
}

#[test]
fn a_vote_needs_a_lunch_that_is_open() {
    let command = || Command::CastVote {
        member_id: "member-1".to_owned(),
        approved_place_ids: ids(&["a"]),
    };
    assert_eq!(
        apply_command(None, command(), now()),
        Err(DomainError::NoLunch)
    );

    let closed = Lunch::restore(LunchRecord {
        status: LunchStatus::Closed,
        ..started(Format::EatOut).to_record()
    });
    assert_eq!(
        apply_command(Some(&closed), command(), now()),
        Err(DomainError::Closed)
    );
}

#[test]
fn counts_cover_every_candidate_in_ballot_order() {
    let lunch = vote(
        &vote(&started(Format::EatOut), "member-1", &["a", "b"]),
        "member-2",
        &["b"],
    );
    let ballot = ballot_of(
        &lunch,
        &BTreeMap::new(),
        &both_places(),
        &nominations(&["a", "b"]),
    );

    assert_eq!(
        counts(&lunch, &ballot),
        [("a".to_owned(), 1), ("b".to_owned(), 2)]
    );
}

#[test]
fn approvals_for_a_place_that_is_not_a_candidate_do_not_count() {
    let lunch = vote(&started(Format::EatOut), "member-1", &["gone", "a"]);
    let ballot = ballot_of(
        &lunch,
        &BTreeMap::new(),
        &both_places(),
        &nominations(&["a"]),
    );

    assert_eq!(counts(&lunch, &ballot), [("a".to_owned(), 1)]);
}

#[test]
fn approvals_stop_counting_when_a_new_attendee_makes_a_place_ineligible() {
    let voted = vote(&started(Format::EatOut), "member-1", &["a", "b"]);
    let lunch = join(&voted, "member-2");
    let restrictions = BTreeMap::from([(
        "member-2".to_owned(),
        BTreeSet::from([RestrictionId::new("vegan")]),
    )]);

    let ballot = ballot_of(
        &lunch,
        &restrictions,
        &both_places(),
        &nominations(&["a", "b"]),
    );

    assert_eq!(counts(&lunch, &ballot), [("a".to_owned(), 1)]);
    assert_eq!(
        lunch.vote_of("member-1").unwrap().approved(),
        &ids(&["a", "b"])
    );
}

#[test]
fn approvals_stop_counting_when_the_nomination_is_withdrawn() {
    let lunch = vote(&started(Format::EatOut), "member-1", &["a", "b"]);
    let mut open = nominations(&["a", "b"]);
    open[1] = open[1].withdraw("member-1").unwrap();

    let ballot = ballot_of(&lunch, &BTreeMap::new(), &both_places(), &open);

    assert_eq!(counts(&lunch, &ballot), [("a".to_owned(), 1)]);
}

#[test]
fn approvals_stop_counting_when_a_place_edit_makes_it_ineligible() {
    let lunch = vote(&started(Format::EatOut), "member-1", &["a", "b"]);
    let edited = vec![
        place("a", &[Service::DineIn], &["vegan"]),
        place("b", &[Service::Delivery], &[]),
    ];

    let ballot = ballot_of(&lunch, &BTreeMap::new(), &edited, &nominations(&["a", "b"]));

    assert_eq!(counts(&lunch, &ballot), [("a".to_owned(), 1)]);
}

#[test]
fn approvals_stop_counting_when_the_format_changed_before_the_lock() {
    let voted = vote(&started(Format::EatOut), "member-1", &["a", "b"]);
    let unlocked = Lunch::restore(LunchRecord {
        format_locked: false,
        ..voted.to_record()
    });
    let change = Command::SetFormat {
        format: Format::OrderIn,
    };
    let lunch = apply_command(Some(&unlocked), change, now()).unwrap();

    let ballot = ballot_of(
        &lunch,
        &BTreeMap::new(),
        &both_places(),
        &nominations(&["a", "b"]),
    );

    assert_eq!(counts(&lunch, &ballot), [("b".to_owned(), 1)]);
}
