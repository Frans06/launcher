//! Ports the application layer depends on. Production wiring passes Cloudflare-backed
//! implementations; tests pass in-memory fakes.

use luncher_core::Timestamp;

/// Source of the current time.
pub trait Clock {
    fn now(&self) -> Timestamp;
}

/// Source of fresh, unique record identifiers.
pub trait IdGen {
    fn new_id(&self) -> String;
}
