use argon2::password_hash::phc::PasswordHash;
use luncher_server::password::{
    Argon2Hasher, DUMMY_HASH, ITERATIONS, MEMORY_KIB, PARALLELISM, hash,
};
use luncher_server::ports::PasswordHasher;

fn params_prefix() -> String {
    format!("$argon2id$v=19$m={MEMORY_KIB},t={ITERATIONS},p={PARALLELISM}$")
}

#[test]
fn a_hash_verifies_its_password_only() {
    let hashed = hash("correct horse", b"0123456789abcdef");

    assert!(hashed.starts_with(&params_prefix()), "{hashed}");
    assert!(Argon2Hasher.verify("correct horse", &hashed));
    assert!(!Argon2Hasher.verify("correct horse ", &hashed));
}

#[test]
fn a_malformed_hash_never_matches() {
    assert!(!Argon2Hasher.verify("", ""));
    assert!(!Argon2Hasher.verify("x", "plain:x"));
}

#[test]
fn the_dummy_hash_parses_with_the_current_parameters() {
    assert!(DUMMY_HASH.starts_with(&params_prefix()), "{DUMMY_HASH}");
    let parsed = PasswordHash::new(DUMMY_HASH).unwrap();
    assert!(parsed.salt.is_some(), "no salt in {DUMMY_HASH}");
    assert!(parsed.hash.is_some(), "no hash output in {DUMMY_HASH}");
    assert!(!Argon2Hasher.verify("", DUMMY_HASH));
    Argon2Hasher.verify_nothing("any password");
}
