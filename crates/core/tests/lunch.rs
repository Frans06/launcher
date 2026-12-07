use luncher_core::Timestamp;
use luncher_core::lunch::{
    Attendee, Command, DomainError, Format, Lunch, LunchDate, LunchStatus, apply_command,
};

const MINUTE: i64 = 60_000;
const NOW: i64 = 1_765_000_000_000;

fn at(minutes_from_now: i64) -> Timestamp {
    Timestamp::from_unix_millis(NOW + minutes_from_now * MINUTE)
}

fn now() -> Timestamp {
    at(0)
}

fn date() -> LunchDate {
    LunchDate::parse("2026-12-05").unwrap()
}

fn start(format: Format) -> Command {
    Command::StartLunch {
        date: date(),
        format,
        departure_time: at(90),
        voting_closes_at: at(80),
        started_by: "member-1".to_owned(),
    }
}

fn started() -> Lunch {
    apply_command(None, start(Format::EatOut), now()).unwrap()
}

fn join(lunch: &Lunch, member: &str) -> Lunch {
    apply_command(
        Some(lunch),
        Command::Join {
            member_id: member.to_owned(),
        },
        now(),
    )
    .unwrap()
}

#[test]
fn a_date_is_an_iso_calendar_day() {
    assert_eq!(date().as_str(), "2026-12-05");
    for bad in [
        "2026-13-01",
        "2026-02-30",
        "26-12-05",
        "2026-12-5",
        "",
        "2026-12-05x",
    ] {
        assert_eq!(LunchDate::parse(bad), None, "{bad}");
    }
    assert!(LunchDate::parse("2028-02-29").is_some());
    assert_eq!(LunchDate::parse("2026-02-29"), None);
    assert_eq!(LunchDate::parse("2100-02-29"), None);
    assert!(LunchDate::parse("2000-02-29").is_some());
}

#[test]
fn start_lunch_opens_a_lunch_with_no_attendees() {
    let lunch = started();

    assert_eq!(lunch.date(), &date());
    assert_eq!(lunch.format(), Format::EatOut);
    assert_eq!(lunch.departure_time(), at(90));
    assert_eq!(lunch.started_by(), "member-1");
    assert_eq!(lunch.status(), LunchStatus::Open);
    assert!(!lunch.format_locked());
    assert!(lunch.attendees().is_empty());
}

#[test]
fn a_second_start_on_the_same_date_is_refused() {
    let lunch = started();

    let again = apply_command(Some(&lunch), start(Format::OrderIn), now());

    assert_eq!(again, Err(DomainError::AlreadyStarted));
}

#[test]
fn a_start_is_refused_when_voting_would_already_be_closed() {
    for (departure, closes) in [(10, 0), (5, -5), (0, -10), (-5, -15)] {
        let command = Command::StartLunch {
            date: date(),
            format: Format::EatOut,
            departure_time: at(departure),
            voting_closes_at: at(closes),
            started_by: "member-1".to_owned(),
        };

        assert_eq!(
            apply_command(None, command, now()),
            Err(DomainError::DepartureTooSoon)
        );
    }
}

#[test]
fn a_start_is_accepted_while_voting_is_still_open() {
    let command = Command::StartLunch {
        date: date(),
        format: Format::EatOut,
        departure_time: at(11),
        voting_closes_at: at(1),
        started_by: "member-1".to_owned(),
    };

    let lunch = apply_command(None, command, now()).unwrap();

    assert_eq!(lunch.departure_time(), at(11));
}

#[test]
fn members_join_once_in_the_order_they_come() {
    let lunch = join(&join(&join(&started(), "member-2"), "member-1"), "member-2");

    let ids: Vec<_> = lunch.attendees().iter().map(Attendee::member_id).collect();
    assert_eq!(ids, ["member-2", "member-1"]);
    assert!(lunch.is_attendee("member-1"));
    assert!(!lunch.is_attendee("member-3"));
}

#[test]
fn an_attendee_sets_and_clears_their_time_limit() {
    let lunch = join(&started(), "member-2");
    let set = |time_limit| Command::SetTimeLimit {
        member_id: "member-2".to_owned(),
        time_limit,
    };

    let limited = apply_command(Some(&lunch), set(Some(at(150))), now()).unwrap();
    assert_eq!(limited.attendees()[0].time_limit(), Some(at(150)));

    let cleared = apply_command(Some(&limited), set(None), now()).unwrap();
    assert_eq!(cleared.attendees()[0].time_limit(), None);
}

#[test]
fn a_time_limit_needs_an_attendee_and_must_be_after_departure() {
    let lunch = join(&started(), "member-2");

    let stranger = Command::SetTimeLimit {
        member_id: "member-3".to_owned(),
        time_limit: Some(at(150)),
    };
    assert_eq!(
        apply_command(Some(&lunch), stranger, now()),
        Err(DomainError::NotAttendee)
    );

    let too_early = Command::SetTimeLimit {
        member_id: "member-2".to_owned(),
        time_limit: Some(at(90)),
    };
    assert_eq!(
        apply_command(Some(&lunch), too_early, now()),
        Err(DomainError::TimeLimitNotAfterDeparture)
    );
}

#[test]
fn any_member_changes_the_format_while_it_is_unlocked() {
    let command = Command::SetFormat {
        format: Format::OrderIn,
    };

    let lunch = apply_command(Some(&started()), command, now()).unwrap();

    assert_eq!(lunch.format(), Format::OrderIn);
}

#[test]
fn commands_other_than_start_need_a_lunch() {
    for command in [
        Command::Join {
            member_id: "member-1".to_owned(),
        },
        Command::SetFormat {
            format: Format::OrderIn,
        },
        Command::SetTimeLimit {
            member_id: "member-1".to_owned(),
            time_limit: None,
        },
    ] {
        assert_eq!(
            apply_command(None, command, now()),
            Err(DomainError::NoLunch)
        );
    }
}

fn restored(format_locked: bool, status: LunchStatus) -> Lunch {
    let record = started().to_record();
    Lunch::restore(luncher_core::lunch::LunchRecord {
        format_locked,
        status,
        ..record
    })
}

#[test]
fn a_locked_format_cannot_change() {
    let command = Command::SetFormat {
        format: Format::OrderIn,
    };

    assert_eq!(
        apply_command(Some(&restored(true, LunchStatus::Open)), command, now()),
        Err(DomainError::FormatLocked)
    );
}

#[test]
fn a_closed_lunch_refuses_changes() {
    let lunch = restored(false, LunchStatus::Closed);
    for command in [
        Command::Join {
            member_id: "member-2".to_owned(),
        },
        Command::SetFormat {
            format: Format::OrderIn,
        },
    ] {
        assert_eq!(
            apply_command(Some(&lunch), command, now()),
            Err(DomainError::Closed)
        );
    }
}

#[test]
fn a_record_round_trips() {
    let lunch = join(&started(), "member-2");

    assert_eq!(Lunch::restore(lunch.to_record()), lunch);
}
