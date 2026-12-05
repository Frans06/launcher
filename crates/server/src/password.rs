//! argon2id password hashing (m = 19 MiB, t = 2, p = 1). The admin CLI hashes; the Worker
//! verifies.

use argon2::password_hash::{PasswordHasher as _, PasswordVerifier as _};
use argon2::{Algorithm, Argon2, Params, Version};

use crate::ports::PasswordHasher;

/// Memory cost in KiB.
pub const MEMORY_KIB: u32 = 19 * 1024;
pub const ITERATIONS: u32 = 2;
pub const PARALLELISM: u32 = 1;

/// A hash of no member's password with the same parameters as [`hash`], verified when the
/// email is unknown.
pub const DUMMY_HASH: &str = "$argon2id$v=19$m=19456,t=2,p=1$bm90LWEtcmVhbC1zYWx0$0000000000000000000000000000000000000000000";

/// The argon2id PHC string for `password` with this `salt` (16 random bytes from the caller).
pub fn hash(password: &str, salt: &[u8; 16]) -> String {
    argon2()
        .hash_password_with_salt(password.as_bytes(), salt)
        .expect("argon2 hashes any password")
        .to_string()
}

fn argon2() -> Argon2<'static> {
    let params = Params::new(MEMORY_KIB, ITERATIONS, PARALLELISM, None).expect("valid params");
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
}

/// Verifies against argon2id PHC strings.
pub struct Argon2Hasher;

impl PasswordHasher for Argon2Hasher {
    fn verify(&self, password: &str, hash: &str) -> bool {
        argon2().verify_password(password.as_bytes(), hash).is_ok()
    }

    fn verify_nothing(&self, password: &str) {
        self.verify(password, DUMMY_HASH);
    }
}
