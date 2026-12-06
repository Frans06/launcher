use luncher_core::nominations::{Nomination, NominationError, NominationId, NominationStatus};
use luncher_core::places::PlaceId;

fn open() -> Nomination {
    Nomination::open(
        NominationId::new("nomination-1"),
        PlaceId::new("place-1"),
        "member-1",
    )
}

#[test]
fn a_new_nomination_is_open_and_names_its_nominator() {
    let nomination = open();

    assert!(nomination.is_open());
    assert_eq!(nomination.status(), NominationStatus::Open);
    assert_eq!(nomination.nominator_id(), "member-1");
    assert_eq!(nomination.place_id(), &PlaceId::new("place-1"));
}

#[test]
fn the_nominator_withdraws_their_nomination() {
    let withdrawn = open().withdraw("member-1").unwrap();

    assert_eq!(withdrawn.status(), NominationStatus::Withdrawn);
    assert!(!withdrawn.is_open());
    assert_eq!(withdrawn.id(), open().id());
}

#[test]
fn another_member_cannot_withdraw_a_nomination() {
    assert_eq!(
        open().withdraw("member-2"),
        Err(NominationError::NotNominator)
    );
}

#[test]
fn a_closed_nomination_cannot_be_withdrawn_again() {
    let withdrawn = open().withdraw("member-1").unwrap();

    assert_eq!(
        withdrawn.withdraw("member-1"),
        Err(NominationError::NotOpen)
    );
}

#[test]
fn a_stored_nomination_keeps_its_status() {
    let won = Nomination::from_parts(
        NominationId::new("nomination-1"),
        PlaceId::new("place-1"),
        "member-1",
        NominationStatus::Won,
    );

    assert!(!won.is_open());
    assert_eq!(won.withdraw("member-1"), Err(NominationError::NotOpen));
}
