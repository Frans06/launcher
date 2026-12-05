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
}

/// Checks a password against a stored hash.
pub trait PasswordHasher {
    /// Whether `password` matches `hash`. A malformed hash never matches.
    fn verify(&self, password: &str, hash: &str) -> bool;

    /// Does the work of one [`verify`](Self::verify) and discards the result, so a sign-in
    /// for an unknown email takes as long as one with a wrong password.
    fn verify_nothing(&self, password: &str);
}
