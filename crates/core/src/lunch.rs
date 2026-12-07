//! Today's Lunch and the commands that change it.
//!
//! [`apply_command`] is the one way to change a Lunch: a command and the current time go
//! in, the new Lunch or a [`DomainError`] comes out.

use std::collections::BTreeSet;

use crate::Timestamp;
use crate::places::PlaceId;

/// A calendar day as `YYYY-MM-DD`, in the team's local time. A team has at most one
/// Lunch per day.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LunchDate(String);

impl LunchDate {
    /// `text` as a date, or `None` when it is not a real `YYYY-MM-DD` day.
    pub fn parse(text: &str) -> Option<Self> {
        let bytes = text.as_bytes();
        let shape_ok = bytes.len() == 10
            && bytes[4] == b'-'
            && bytes[7] == b'-'
            && bytes
                .iter()
                .enumerate()
                .all(|(i, b)| i == 4 || i == 7 || b.is_ascii_digit());
        if !shape_ok {
            return None;
        }
        let year: u32 = text[0..4].parse().ok()?;
        let month: u32 = text[5..7].parse().ok()?;
        let day: u32 = text[8..10].parse().ok()?;
        let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
        let days_in_month = match month {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            4 | 6 | 9 | 11 => 30,
            2 if leap => 29,
            2 => 28,
            _ => return None,
        };
        (1..=days_in_month)
            .contains(&day)
            .then(|| Self(text.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// How the team eats: out at the Place (needs dine-in) or in the office (needs delivery
/// or takeaway).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Format {
    EatOut,
    OrderIn,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LunchStatus {
    Open,
    /// Voting closed; the Lunch takes no more commands.
    Closed,
}

/// A Team member who joined the Lunch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attendee {
    member_id: String,
    time_limit: Option<Timestamp>,
}

impl Attendee {
    pub fn new(member_id: impl Into<String>, time_limit: Option<Timestamp>) -> Self {
        Self {
            member_id: member_id.into(),
            time_limit,
        }
    }

    pub fn member_id(&self) -> &str {
        &self.member_id
    }

    /// When the Attendee must be back. Candidates that cannot make it get a flag.
    pub fn time_limit(&self) -> Option<Timestamp> {
        self.time_limit
    }
}

/// The outcome of a Lunch when voting closes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LunchResult {
    Winner(PlaceId),
    /// Nobody voted, or no Candidate got an approval.
    NoWinner,
}

/// An Attendee's approval Vote: the Places they would go to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Vote {
    member_id: String,
    approved: BTreeSet<PlaceId>,
}

impl Vote {
    pub fn new(member_id: impl Into<String>, approved: BTreeSet<PlaceId>) -> Self {
        Self {
            member_id: member_id.into(),
            approved,
        }
    }

    pub fn member_id(&self) -> &str {
        &self.member_id
    }

    /// May name Places that are not Candidates; those approvals do not count.
    pub fn approved(&self) -> &BTreeSet<PlaceId> {
        &self.approved
    }
}

/// Every field of a [`Lunch`], for storage. [`Lunch::restore`] rebuilds the Lunch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LunchRecord {
    pub date: LunchDate,
    pub format: Format,
    pub departure_time: Timestamp,
    pub started_by: String,
    pub format_locked: bool,
    pub status: LunchStatus,
    /// In the order they joined.
    pub attendees: Vec<Attendee>,
    /// One per voter, in the order of their first Vote.
    pub votes: Vec<Vote>,
    /// Set when voting closes.
    pub result: Option<LunchResult>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lunch {
    record: LunchRecord,
}

impl Lunch {
    pub fn restore(record: LunchRecord) -> Self {
        Self { record }
    }

    pub fn to_record(&self) -> LunchRecord {
        self.record.clone()
    }

    pub fn date(&self) -> &LunchDate {
        &self.record.date
    }

    pub fn format(&self) -> Format {
        self.record.format
    }

    pub fn departure_time(&self) -> Timestamp {
        self.record.departure_time
    }

    pub fn started_by(&self) -> &str {
        &self.record.started_by
    }

    /// True from the first Vote on; the Format can no longer change.
    pub fn format_locked(&self) -> bool {
        self.record.format_locked
    }

    pub fn status(&self) -> LunchStatus {
        self.record.status
    }

    /// In the order they joined.
    pub fn attendees(&self) -> &[Attendee] {
        &self.record.attendees
    }

    pub fn is_attendee(&self, member_id: &str) -> bool {
        self.record
            .attendees
            .iter()
            .any(|attendee| attendee.member_id == member_id)
    }

    /// One per voter, in the order of their first Vote.
    pub fn votes(&self) -> &[Vote] {
        &self.record.votes
    }

    /// `None` until voting closes.
    pub fn result(&self) -> Option<&LunchResult> {
        self.record.result.as_ref()
    }

    pub fn vote_of(&self, member_id: &str) -> Option<&Vote> {
        self.record
            .votes
            .iter()
            .find(|vote| vote.member_id == member_id)
    }
}

/// A change to the day's Lunch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// Refused when `voting_closes_at` is not after `now`. Compute it with
    /// [`crate::voting::voting_closes_at`].
    StartLunch {
        date: LunchDate,
        format: Format,
        departure_time: Timestamp,
        voting_closes_at: Timestamp,
        started_by: String,
    },
    SetFormat {
        format: Format,
    },
    /// Joining again changes nothing.
    Join {
        member_id: String,
    },
    /// `None` clears the Time limit.
    SetTimeLimit {
        member_id: String,
        time_limit: Option<Timestamp>,
    },
    /// Replaces the member's earlier Vote. A first Vote makes the member an Attendee and
    /// locks the Format.
    CastVote {
        member_id: String,
        approved_place_ids: BTreeSet<PlaceId>,
    },
    /// Closes voting with `result`; every later command is refused.
    CloseVoting {
        result: LunchResult,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DomainError {
    /// The day already has a Lunch.
    AlreadyStarted,
    /// The day has no Lunch yet.
    NoLunch,
    /// Voting for a Lunch with this Departure time would already be closed.
    DepartureTooSoon,
    /// The first Vote locked the Format.
    FormatLocked,
    /// Voting closed.
    Closed,
    /// Only an Attendee can set a Time limit.
    NotAttendee,
    TimeLimitNotAfterDeparture,
}

/// `command` applied to the day's Lunch (`None` when nobody started one) at `now`.
pub fn apply_command(
    lunch: Option<&Lunch>,
    command: Command,
    now: Timestamp,
) -> Result<Lunch, DomainError> {
    let (lunch, command) = match (lunch, command) {
        (
            None,
            Command::StartLunch {
                date,
                format,
                departure_time,
                voting_closes_at,
                started_by,
            },
        ) => {
            if voting_closes_at <= now {
                return Err(DomainError::DepartureTooSoon);
            }
            return Ok(Lunch::restore(LunchRecord {
                date,
                format,
                departure_time,
                started_by,
                format_locked: false,
                status: LunchStatus::Open,
                attendees: Vec::new(),
                votes: Vec::new(),
                result: None,
            }));
        }
        (Some(_), Command::StartLunch { .. }) => return Err(DomainError::AlreadyStarted),
        (None, _) => return Err(DomainError::NoLunch),
        (Some(lunch), command) => (lunch, command),
    };
    if lunch.status() == LunchStatus::Closed {
        return Err(DomainError::Closed);
    }
    let mut record = lunch.to_record();
    match command {
        Command::StartLunch { .. } => return Err(DomainError::AlreadyStarted),
        Command::SetFormat { format } => {
            if record.format_locked {
                return Err(DomainError::FormatLocked);
            }
            record.format = format;
        }
        Command::Join { member_id } => {
            if !lunch.is_attendee(&member_id) {
                record.attendees.push(Attendee::new(member_id, None));
            }
        }
        Command::SetTimeLimit {
            member_id,
            time_limit,
        } => {
            if time_limit.is_some_and(|limit| limit <= record.departure_time) {
                return Err(DomainError::TimeLimitNotAfterDeparture);
            }
            let attendee = record
                .attendees
                .iter_mut()
                .find(|attendee| attendee.member_id == member_id)
                .ok_or(DomainError::NotAttendee)?;
            attendee.time_limit = time_limit;
        }
        Command::CastVote {
            member_id,
            approved_place_ids,
        } => {
            if !lunch.is_attendee(&member_id) {
                record
                    .attendees
                    .push(Attendee::new(member_id.clone(), None));
            }
            record.format_locked = true;
            let vote = Vote::new(member_id, approved_place_ids);
            match record
                .votes
                .iter_mut()
                .find(|earlier| earlier.member_id == vote.member_id)
            {
                Some(earlier) => *earlier = vote,
                None => record.votes.push(vote),
            }
        }
        Command::CloseVoting { result } => {
            record.status = LunchStatus::Closed;
            record.result = Some(result);
        }
    }
    Ok(Lunch::restore(record))
}
