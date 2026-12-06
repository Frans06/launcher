//! Nominations: a member's standing suggestion of a Place, not tied to any day.
//!
//! A Nomination stays open until its Place wins a Lunch or its nominator withdraws it.

use crate::places::PlaceId;

/// Identifies a Nomination.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NominationId(String);

impl NominationId {
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NominationStatus {
    Open,
    /// Its Place won a Lunch.
    Won,
    Withdrawn,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NominationError {
    /// Only the nominator can withdraw a Nomination.
    NotNominator,
    /// The Nomination already won or was withdrawn.
    NotOpen,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Nomination {
    id: NominationId,
    place_id: PlaceId,
    nominator_id: String,
    status: NominationStatus,
}

impl Nomination {
    /// A new open Nomination of `place_id` by the member `nominator_id`.
    pub fn open(id: NominationId, place_id: PlaceId, nominator_id: impl Into<String>) -> Self {
        Self::from_parts(id, place_id, nominator_id, NominationStatus::Open)
    }

    /// A Nomination as stored, with any status.
    pub fn from_parts(
        id: NominationId,
        place_id: PlaceId,
        nominator_id: impl Into<String>,
        status: NominationStatus,
    ) -> Self {
        Self {
            id,
            place_id,
            nominator_id: nominator_id.into(),
            status,
        }
    }

    pub fn id(&self) -> &NominationId {
        &self.id
    }

    pub fn place_id(&self) -> &PlaceId {
        &self.place_id
    }

    pub fn nominator_id(&self) -> &str {
        &self.nominator_id
    }

    pub fn status(&self) -> NominationStatus {
        self.status
    }

    pub fn is_open(&self) -> bool {
        self.status == NominationStatus::Open
    }

    /// This Nomination after its Place won a Lunch. Only an open Nomination can win.
    pub fn win(&self) -> Result<Self, NominationError> {
        if !self.is_open() {
            return Err(NominationError::NotOpen);
        }
        Ok(Self {
            status: NominationStatus::Won,
            ..self.clone()
        })
    }

    /// This Nomination withdrawn by the member `by`. Only the nominator can withdraw, and
    /// only while it is open.
    pub fn withdraw(&self, by: &str) -> Result<Self, NominationError> {
        if by != self.nominator_id {
            return Err(NominationError::NotNominator);
        }
        if !self.is_open() {
            return Err(NominationError::NotOpen);
        }
        Ok(Self {
            status: NominationStatus::Withdrawn,
            ..self.clone()
        })
    }
}
