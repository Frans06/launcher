//! The ballot of a Lunch: which Places are Candidates, where each comes from, which
//! Attendees it cannot get back in time, and the rank order.

use std::collections::{BTreeMap, BTreeSet};

use crate::lunch::{Format, Lunch, LunchDate};
use crate::nominations::Nomination;
use crate::places::{Place, PlaceId, RestrictionId, Service};

/// Team-wide values. [`Settings::default`] gives the confirmed v1 values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settings {
    /// How many Recent winners the fallback ballot holds.
    pub recent_winners_count: usize,
    /// Voting closes this many minutes before the Departure time.
    pub voting_close_lead_minutes: u32,
    /// Minutes the team spends eating.
    pub eat_minutes: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            recent_winners_count: 5,
            voting_close_lead_minutes: 10,
            eat_minutes: 30,
        }
    }
}

/// A Lunch win: the team went to `place_id` on `date`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Visit {
    place_id: PlaceId,
    date: LunchDate,
}

impl Visit {
    pub fn new(place_id: PlaceId, date: LunchDate) -> Self {
        Self { place_id, date }
    }

    pub fn place_id(&self) -> &PlaceId {
        &self.place_id
    }

    pub fn date(&self) -> &LunchDate {
        &self.date
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CandidateSource {
    Nomination,
    RecentWinner,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    place: Place,
    source: CandidateSource,
    flagged_for: Vec<String>,
}

impl Candidate {
    pub fn place(&self) -> &Place {
        &self.place
    }

    pub fn source(&self) -> CandidateSource {
        self.source
    }

    /// The Attendees this Place cannot get back by their Time limit, in join order.
    pub fn flagged_for(&self) -> &[String] {
        &self.flagged_for
    }

    pub fn is_flagged(&self) -> bool {
        !self.flagged_for.is_empty()
    }
}

/// Candidates in rank order: unflagged first, then flagged, each by name ignoring case.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ballot {
    candidates: Vec<Candidate>,
}

impl Ballot {
    pub fn candidates(&self) -> &[Candidate] {
        &self.candidates
    }

    pub fn is_empty(&self) -> bool {
        self.candidates.is_empty()
    }
}

/// The ballot of `lunch`.
///
/// `restrictions` maps a member id to that member's Restrictions; only Attendees count.
/// Candidates are the eligible Places of `open_nominations`, or, when none is eligible,
/// the [`Settings::recent_winners_count`] most recent distinct eligible Places of `visits`.
pub fn build_ballot(
    lunch: &Lunch,
    restrictions: &BTreeMap<String, BTreeSet<RestrictionId>>,
    places: &[Place],
    open_nominations: &[Nomination],
    visits: &[Visit],
    settings: &Settings,
) -> Ballot {
    let required: BTreeSet<&RestrictionId> = lunch
        .attendees()
        .iter()
        .filter_map(|attendee| restrictions.get(attendee.member_id()))
        .flatten()
        .collect();
    let eligible = |place: &Place| {
        place.serves_all(required.iter().copied()) && matches_format(place, lunch.format())
    };
    let find = |id: &PlaceId| places.iter().find(|place| place.id() == id);

    let mut seen = BTreeSet::new();
    let mut chosen: Vec<(&Place, CandidateSource)> = open_nominations
        .iter()
        .filter(|nomination| nomination.is_open())
        .filter_map(|nomination| find(nomination.place_id()))
        .filter(|place| eligible(place) && seen.insert(place.id().clone()))
        .map(|place| (place, CandidateSource::Nomination))
        .collect();
    if chosen.is_empty() {
        let mut newest_first: Vec<&Visit> = visits.iter().collect();
        newest_first.sort_by(|a, b| b.date().cmp(a.date()));
        chosen = newest_first
            .into_iter()
            .filter_map(|visit| find(visit.place_id()))
            .filter(|place| eligible(place) && seen.insert(place.id().clone()))
            .take(settings.recent_winners_count)
            .map(|place| (place, CandidateSource::RecentWinner))
            .collect();
    }

    let mut candidates: Vec<Candidate> = chosen
        .into_iter()
        .map(|(place, source)| Candidate {
            place: place.clone(),
            source,
            flagged_for: flagged_for(lunch, place, settings),
        })
        .collect();
    candidates.sort_by_key(|candidate| {
        (
            candidate.is_flagged(),
            candidate.place.name().to_lowercase(),
        )
    });
    Ballot { candidates }
}

/// `ballot` without the Candidates whose Walk time is over `max_walk_minutes`. A view for
/// one Attendee; the Lunch does not change.
pub fn filter_by_walk_time(ballot: &Ballot, max_walk_minutes: u32) -> Ballot {
    Ballot {
        candidates: ballot
            .candidates
            .iter()
            .filter(|candidate| candidate.place.walk_minutes() <= max_walk_minutes)
            .cloned()
            .collect(),
    }
}

fn matches_format(place: &Place, format: Format) -> bool {
    match format {
        Format::EatOut => place.offers(Service::DineIn),
        Format::OrderIn => place.offers(Service::Delivery) || place.offers(Service::Takeaway),
    }
}

/// The Attendees `place` cannot get back by their Time limit.
///
/// Eat out, and order in from a takeaway-only Place: back at
/// `departure + 2 × walk + eat`. Order in from a delivery Place: back at
/// `departure + eat`. Flagged when that is after the Time limit.
fn flagged_for(lunch: &Lunch, place: &Place, settings: &Settings) -> Vec<String> {
    const MINUTE_MS: i64 = 60_000;
    let walk_both_ways = 2 * i64::from(place.walk_minutes());
    let away_minutes = match lunch.format() {
        Format::OrderIn if place.offers(Service::Delivery) => i64::from(settings.eat_minutes),
        _ => walk_both_ways + i64::from(settings.eat_minutes),
    };
    let back_ms = lunch.departure_time().unix_millis() + away_minutes * MINUTE_MS;
    lunch
        .attendees()
        .iter()
        .filter(|attendee| {
            attendee
                .time_limit()
                .is_some_and(|limit| back_ms > limit.unix_millis())
        })
        .map(|attendee| attendee.member_id().to_owned())
        .collect()
}
