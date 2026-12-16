mod common;

use common::*;
use split_core::{GroupId, MemberId, Settlement, SettlementError, SettlementId, create_settlement};

fn settle(from: &MemberId, to: &MemberId, amount: i64) -> Result<Settlement, SettlementError> {
    create_settlement(
        SettlementId::new("s1"),
        GroupId::new("g1"),
        "USD".to_string(),
        from.clone(),
        to.clone(),
        amount,
        from.clone(),
        at("2026-08-27T00:00:00Z"),
    )
}

#[test]
fn builds_a_settlement_recording_that_one_member_paid_another() {
    let (alice, bob) = (id("alice"), id("bob"));

    let paid = settle(&bob, &alice, 2000).unwrap();

    assert_eq!(paid, settlement("s1", &bob, &alice, 2000, "2026-08-27T00:00:00Z"));
}

#[test]
fn rejects_a_zero_or_negative_amount() {
    assert_eq!(
        settle(&id("bob"), &id("alice"), 0),
        Err(SettlementError::NotPositive(0))
    );
    assert_eq!(
        settle(&id("bob"), &id("alice"), -1),
        Err(SettlementError::NotPositive(-1))
    );
}

#[test]
fn rejects_settling_with_yourself() {
    assert_eq!(settle(&id("alice"), &id("alice"), 2000), Err(SettlementError::WithSelf));
    assert_eq!(SettlementError::WithSelf.to_string(), "Cannot settle with yourself");
}
