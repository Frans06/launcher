//! Approval counts, the tally that picks the winner, and when voting closes.

use crate::Timestamp;
use crate::ballot::{Ballot, Settings, Visit};
use crate::lunch::{Lunch, LunchDate, LunchResult};
use crate::nominations::{Nomination, NominationId};
use crate::places::PlaceId;

/// When voting closes: [`Settings::voting_close_lead_minutes`] before `departure_time`.
pub fn voting_closes_at(departure_time: Timestamp, settings: &Settings) -> Timestamp {
    let lead = i64::from(settings.voting_close_lead_minutes) * 60_000;
    Timestamp::from_unix_millis(departure_time.unix_millis() - lead)
}

/// The Candidate of `ballot` with the most approvals among `lunch`'s Votes. A tie goes to
/// the Place whose last Visit in `visits` is oldest (never visited counts as oldest), then
/// to the first name in alphabetical order, ignoring case. `NoWinner` when no Candidate
/// has an approval. Pass the Ballot built for the Lunch as it stands, before any Walk time
/// filter.
pub fn tally(lunch: &Lunch, ballot: &Ballot, visits: &[Visit]) -> LunchResult {
    let last_visit = |id: &PlaceId| -> Option<&LunchDate> {
        visits
            .iter()
            .filter(|visit| visit.place_id() == id)
            .map(Visit::date)
            .max()
    };
    let counts = approval_counts(lunch, ballot);
    ballot
        .candidates()
        .iter()
        .zip(counts)
        .filter(|(_, (_, count))| *count > 0)
        .min_by(|(a, (_, a_count)), (b, (_, b_count))| {
            b_count
                .cmp(a_count)
                .then_with(|| last_visit(a.place().id()).cmp(&last_visit(b.place().id())))
                .then_with(|| {
                    a.place()
                        .name()
                        .to_lowercase()
                        .cmp(&b.place().name().to_lowercase())
                })
                .then_with(|| a.place().id().cmp(b.place().id()))
        })
        .map_or(LunchResult::NoWinner, |(candidate, _)| {
            LunchResult::Winner(candidate.place().id().clone())
        })
}

/// The open Nominations in `open_nominations` that `result` closes: those of the winning
/// Place. Empty for `NoWinner`.
pub fn nominations_to_close(
    result: &LunchResult,
    open_nominations: &[Nomination],
) -> Vec<NominationId> {
    let LunchResult::Winner(place_id) = result else {
        return Vec::new();
    };
    open_nominations
        .iter()
        .filter(|nomination| nomination.is_open() && nomination.place_id() == place_id)
        .map(|nomination| nomination.id().clone())
        .collect()
}

/// Each Candidate of `ballot` with the number of `lunch`'s Votes that approve it, in
/// Ballot order. Approvals of Places that are not on `ballot` do not count, so pass the
/// Ballot built for the Lunch as it stands, before any Walk time filter.
pub fn approval_counts(lunch: &Lunch, ballot: &Ballot) -> Vec<(PlaceId, u32)> {
    ballot
        .candidates()
        .iter()
        .map(|candidate| {
            let id = candidate.place().id();
            let count = lunch
                .votes()
                .iter()
                .filter(|vote| vote.approved().contains(id))
                .count();
            (id.clone(), u32::try_from(count).unwrap_or(u32::MAX))
        })
        .collect()
}
