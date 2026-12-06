//! Approval counts for a Lunch's Ballot.

use crate::ballot::Ballot;
use crate::lunch::Lunch;
use crate::places::PlaceId;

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
