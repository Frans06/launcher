use std::time::Instant;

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
}

#[test]
fn verify_nothing_does_the_work_of_a_real_verify() {
    let real = hash("correct horse", b"0123456789abcdef");
    let time = |work: &dyn Fn()| {
        let start = Instant::now();
        work();
        start.elapsed()
    };
    // The fastest of three runs, so a busy machine slows neither side alone.
    let fastest = |work: &dyn Fn()| (0..3).map(|_| time(work)).min().unwrap();

    let verify = fastest(&|| {
        Argon2Hasher.verify("wrong", &real);
    });
    let dummy = fastest(&|| Argon2Hasher.verify_nothing("wrong"));

    assert!(
        dummy * 4 >= verify,
        "verify_nothing {dummy:?}, verify {verify:?}"
    );
}
