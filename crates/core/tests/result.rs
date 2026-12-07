use std::collections::{BTreeMap, BTreeSet};

use luncher_core::Timestamp;
use luncher_core::ballot::{Ballot, Settings, Visit, build_ballot};
use luncher_core::lunch::{
    Command, DomainError, Format, Lunch, LunchDate, LunchResult, LunchStatus, apply_command,
};
use luncher_core::nominations::{Nomination, NominationId, NominationStatus};
use luncher_core::places::{Place, PlaceId, Service};
use luncher_core::voting::{nominations_to_close, tally, voting_closes_at};

const MINUTE: i64 = 60_000;
const NOW: i64 = 1_765_000_000_000;

fn now() -> Timestamp {
    Timestamp::from_unix_millis(NOW)
}

fn place(id: &str, name: &str) -> Place {
    Place::new(
        PlaceId::new(id),
        name,
        5,
        [Service::DineIn].into_iter().collect(),
        BTreeSet::new(),
    )
    .unwrap()
}

fn open_nominations(places: &[&str]) -> Vec<Nomination> {
    places
        .iter()
        .enumerate()
        .map(|(i, id)| {
            Nomination::open(NominationId::new(format!("n{i}")), PlaceId::new(*id), "m1")
        })
        .collect()
}

fn started() -> Lunch {
    let start = Command::StartLunch {
        date: LunchDate::parse("2026-12-05").unwrap(),
        format: Format::EatOut,
        departure_time: Timestamp::from_unix_millis(NOW + 90 * MINUTE),
        voting_closes_at: Timestamp::from_unix_millis(NOW + 80 * MINUTE),
        started_by: "m1".to_owned(),
    };
    apply_command(None, start, now()).unwrap()
}

fn voted(votes: &[(&str, &[&str])]) -> Lunch {
    votes.iter().fold(started(), |lunch, (member, approved)| {
        let command = Command::CastVote {
            member_id: (*member).to_owned(),
            approved_place_ids: approved.iter().map(|id| PlaceId::new(*id)).collect(),
        };
        apply_command(Some(&lunch), command, now()).unwrap()
    })
}

fn ballot(lunch: &Lunch, places: &[Place]) -> Ballot {
    let ids: Vec<&str> = places.iter().map(|p| p.id().as_str()).collect();
    build_ballot(
        lunch,
        &BTreeMap::new(),
        places,
        &open_nominations(&ids),
        &[],
        &Settings::default(),
    )
}

fn visit(place: &str, date: &str) -> Visit {
    Visit::new(PlaceId::new(place), LunchDate::parse(date).unwrap())
}

fn winner(id: &str) -> LunchResult {
    LunchResult::Winner(PlaceId::new(id))
}

#[test]
fn voting_closes_the_settings_lead_before_the_departure() {
    let departure = Timestamp::from_unix_millis(NOW + 90 * MINUTE);
    let settings = Settings {
        voting_close_lead_minutes: 15,
        ..Settings::default()
    };

    assert_eq!(
        voting_closes_at(departure, &settings),
        Timestamp::from_unix_millis(NOW + 75 * MINUTE)
    );
    assert_eq!(
        voting_closes_at(departure, &Settings::default()),
        Timestamp::from_unix_millis(NOW + 80 * MINUTE)
    );
}

#[test]
fn the_candidate_with_the_most_approvals_wins() {
    let places = [place("a", "Alpha"), place("b", "Bravo")];
    let lunch = voted(&[("m1", &["a", "b"]), ("m2", &["b"])]);

    assert_eq!(tally(&lunch, &ballot(&lunch, &places), &[]), winner("b"));
}

#[test]
fn a_tie_goes_to_the_place_with_the_oldest_last_visit() {
    let places = [place("a", "Alpha"), place("b", "Bravo")];
    let lunch = voted(&[("m1", &["a", "b"])]);
    let visits = [
        visit("a", "2026-11-01"),
        visit("a", "2026-12-01"),
        visit("b", "2026-11-15"),
    ];

    assert_eq!(
        tally(&lunch, &ballot(&lunch, &places), &visits),
        winner("b")
    );
}

#[test]
fn a_place_never_visited_counts_as_the_oldest() {
    let places = [place("a", "Alpha"), place("b", "Bravo")];
    let lunch = voted(&[("m1", &["a", "b"])]);
    let visits = [visit("a", "2020-01-01")];

    assert_eq!(
        tally(&lunch, &ballot(&lunch, &places), &visits),
        winner("b")
    );
}

#[test]
fn a_tie_on_visits_goes_to_the_first_name_in_alphabetical_order() {
    let places = [place("z", "bistro"), place("y", "Café")];
    let lunch = voted(&[("m1", &["z", "y"])]);
    let visits = [visit("z", "2026-11-01"), visit("y", "2026-11-01")];

    assert_eq!(
        tally(&lunch, &ballot(&lunch, &places), &visits),
        winner("z")
    );
}

#[test]
fn no_votes_or_no_approvals_give_no_winner() {
    let places = [place("a", "Alpha")];
    let nobody = started();
    let empty = voted(&[("m1", &[])]);
    let elsewhere = voted(&[("m1", &["gone"])]);

    for lunch in [nobody, empty, elsewhere] {
        assert_eq!(
            tally(&lunch, &ballot(&lunch, &places), &[]),
            LunchResult::NoWinner
        );
    }
}

#[test]
fn an_empty_ballot_gives_no_winner() {
    let lunch = voted(&[("m1", &["a"])]);

    assert_eq!(
        tally(&lunch, &ballot(&lunch, &[]), &[]),
        LunchResult::NoWinner
    );
}

#[test]
fn a_win_closes_the_open_nominations_of_the_winner_only() {
    let mut open = open_nominations(&["a", "b", "a"]);
    open.push(Nomination::from_parts(
        NominationId::new("old"),
        PlaceId::new("a"),
        "m2",
        NominationStatus::Withdrawn,
    ));

    let closing = nominations_to_close(&winner("a"), &open);

    assert_eq!(closing, [NominationId::new("n0"), NominationId::new("n2")]);
    assert!(nominations_to_close(&LunchResult::NoWinner, &open).is_empty());
}

#[test]
fn closing_voting_records_the_result_and_refuses_later_commands() {
    let lunch = voted(&[("m1", &["a"])]);

    let closed = apply_command(
        Some(&lunch),
        Command::CloseVoting {
            result: winner("a"),
        },
        now(),
    )
    .unwrap();

    assert_eq!(closed.status(), LunchStatus::Closed);
    assert_eq!(closed.result(), Some(&winner("a")));
    let vote = Command::CastVote {
        member_id: "m2".to_owned(),
        approved_place_ids: BTreeSet::new(),
    };
    assert_eq!(
        apply_command(Some(&closed), vote, now()),
        Err(DomainError::Closed)
    );
    let again = Command::CloseVoting {
        result: LunchResult::NoWinner,
    };
    assert_eq!(
        apply_command(Some(&closed), again, now()),
        Err(DomainError::Closed)
    );
}

#[test]
fn an_open_lunch_has_no_result() {
    assert_eq!(started().result(), None);
}

#[test]
fn a_won_nomination_is_no_longer_open() {
    let nomination = &open_nominations(&["a"])[0];

    let won = nomination.win().unwrap();

    assert_eq!(won.status(), NominationStatus::Won);
    assert!(won.win().is_err());
}

#[test]
fn places_with_the_same_name_tie_to_the_same_winner_in_any_order() {
    let lunch = voted(&[("m1", &["x", "y"])]);
    let forward = [place("x", "Deli"), place("y", "deli")];
    let backward = [place("y", "deli"), place("x", "Deli")];

    assert_eq!(tally(&lunch, &ballot(&lunch, &forward), &[]), winner("x"));
    assert_eq!(tally(&lunch, &ballot(&lunch, &backward), &[]), winner("x"));
}
