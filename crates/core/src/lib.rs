//! Lunch domain core. Pure functions over immutable values; builds for native and `wasm32`.
//! Callers pass the current time in as a [`Timestamp`]; nothing here reads a clock.

pub mod ballot;
pub mod lunch;
pub mod nominations;
pub mod places;
pub mod voting;

/// A point in time, in milliseconds since the Unix epoch (UTC).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Timestamp(i64);

impl Timestamp {
    pub const fn from_unix_millis(millis: i64) -> Self {
        Self(millis)
    }

    pub const fn unix_millis(self) -> i64 {
        self.0
    }
}
