//! Ports the application layer depends on. Production wiring passes Cloudflare-backed
//! implementations; tests pass in-memory fakes.

use luncher_api::LunchEvent;
use luncher_core::Timestamp;
use luncher_core::ballot::{Settings, Visit};
use luncher_core::lunch::{Lunch, LunchDate};
use luncher_core::nominations::{Nomination, NominationId};
use luncher_core::places::{Location, Place, PlaceId, Restriction, RestrictionId};

/// Source of the current time.
pub trait Clock {
    fn now(&self) -> Timestamp;
}

/// Source of fresh, unique record identifiers.
pub trait IdGen {
    fn new_id(&self) -> String;
}

/// A Team member's account as the server stores it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    pub id: String,
    pub name: String,
    /// Trimmed and lowercased.
    pub email: String,
    /// argon2id PHC string.
    pub password_hash: String,
    /// When the password was last set; sessions issued before it are refused.
    pub password_changed_at: Timestamp,
}

/// An email as accounts store it: trimmed and lowercased.
pub fn normalize_email(email: &str) -> String {
    email.trim().to_lowercase()
}

/// The account store could not answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoreError(pub String);

/// Read access to accounts.
pub trait AccountStore {
    /// The account with this trimmed, lowercased email, if any.
    fn find_by_email(
        &self,
        email: &str,
    ) -> impl Future<Output = Result<Option<Account>, StoreError>>;

    /// The account with this id, if any.
    fn find_by_id(&self, id: &str) -> impl Future<Output = Result<Option<Account>, StoreError>>;

    /// Every account, in no particular order.
    fn list_accounts(&self) -> impl Future<Output = Result<Vec<Account>, StoreError>>;
}

/// Checks a password against a stored hash.
pub trait PasswordHasher {
    /// Whether `password` matches `hash`. A malformed hash never matches.
    fn verify(&self, password: &str, hash: &str) -> bool;

    /// Does the work of one [`verify`](Self::verify) and discards the result, so a sign-in
    /// for an unknown email takes as long as one with a wrong password.
    fn verify_nothing(&self, password: &str);
}

/// The shared Restriction list, each member's own Restrictions, and the Places.
pub trait PlaceStore {
    /// Every Restriction on the shared list, in no particular order.
    fn list_restrictions(&self) -> impl Future<Output = Result<Vec<Restriction>, StoreError>>;

    /// Adds `restriction`. `Ok(false)` when a Restriction with the same name, ignoring
    /// case, already exists; nothing is added then.
    fn add_restriction(
        &self,
        restriction: &Restriction,
    ) -> impl Future<Output = Result<bool, StoreError>>;

    /// The Restrictions the member chose, in no particular order. Empty when none.
    fn member_restrictions(
        &self,
        member_id: &str,
    ) -> impl Future<Output = Result<Vec<RestrictionId>, StoreError>>;

    /// Replaces the member's Restrictions with `restriction_ids`.
    fn set_member_restrictions(
        &self,
        member_id: &str,
        restriction_ids: &[RestrictionId],
    ) -> impl Future<Output = Result<(), StoreError>>;

    /// Every Place, in no particular order.
    fn list_places(&self) -> impl Future<Output = Result<Vec<Place>, StoreError>>;

    fn find_place(&self, id: &PlaceId) -> impl Future<Output = Result<Option<Place>, StoreError>>;

    /// Stores `place`, replacing any Place with the same id.
    fn save_place(&self, place: &Place) -> impl Future<Output = Result<(), StoreError>>;

    /// The office pin on the map, if an admin set it.
    fn office_location(&self) -> impl Future<Output = Result<Option<Location>, StoreError>>;

    /// Every open Nomination, in no particular order.
    fn list_open_nominations(&self) -> impl Future<Output = Result<Vec<Nomination>, StoreError>>;

    /// Adds the open `nomination`. `Ok(false)` when its nominator already has an open
    /// Nomination of the same Place; nothing is added then.
    fn add_nomination(
        &self,
        nomination: &Nomination,
    ) -> impl Future<Output = Result<bool, StoreError>>;

    /// The Nomination with this id, whatever its status.
    fn find_nomination(
        &self,
        id: &NominationId,
    ) -> impl Future<Output = Result<Option<Nomination>, StoreError>>;

    /// Stores the status of `nomination`, which must exist.
    fn save_nomination(
        &self,
        nomination: &Nomination,
    ) -> impl Future<Output = Result<(), StoreError>>;
}

/// Each day's Lunch. Only the Lunch command handler writes it.
pub trait LunchStore {
    fn find_lunch(
        &self,
        date: &LunchDate,
    ) -> impl Future<Output = Result<Option<Lunch>, StoreError>>;

    /// Adds a new Lunch. `Ok(false)` when its date already has one; nothing is added then.
    fn insert_lunch(&self, lunch: &Lunch) -> impl Future<Output = Result<bool, StoreError>>;

    /// Replaces the stored Lunch of the same date, which must exist.
    fn update_lunch(&self, lunch: &Lunch) -> impl Future<Output = Result<(), StoreError>>;

    /// Stores `lunch` (closed, with its result), sets the Nominations `won` to won and adds
    /// `visit`, all or nothing.
    fn record_result(
        &self,
        lunch: &Lunch,
        won: &[NominationId],
        visit: Option<&Visit>,
    ) -> impl Future<Output = Result<(), StoreError>>;

    /// Every Visit, in no particular order.
    fn list_visits(&self) -> impl Future<Output = Result<Vec<Visit>, StoreError>>;

    /// The team-wide Settings.
    fn settings(&self) -> impl Future<Output = Result<Settings, StoreError>>;
}

/// Sends a realtime event to every app connected to the Lunch's day. Delivery is best
/// effort: an app that misses an event reloads the Lunch when it reconnects.
pub trait Notifier {
    fn notify(&self, event: &LunchEvent) -> impl Future<Output = ()>;
}

/// Limits sign-in attempts, so that no client makes the server do unlimited password work.
pub trait SignInLimiter {
    /// Counts one sign-in attempt from `client` (its IP address; `None` when unknown) for
    /// the normalized `email`. `false` when the attempt is over the limit and must not run.
    /// A limiter that cannot answer returns `true`.
    fn allow(&self, client: Option<&str>, email: &str) -> impl Future<Output = bool>;
}
