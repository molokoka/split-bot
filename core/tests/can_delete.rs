mod common;

use common::*;
use split_core::{can_delete_expense, can_delete_settlement};

#[test]
fn the_original_payer_can_delete_their_own_expense() {
    let dinner = expense(
        "e1",
        "USD",
        9000,
        &id("alice"),
        "2026-08-27T00:00:00Z",
        vec![share(&id("alice"), 9000)],
    );
    assert!(can_delete_expense(&dinner, &id("alice"), false));
}

#[test]
fn a_group_admin_can_delete_someone_elses_expense() {
    let dinner = expense(
        "e1",
        "USD",
        9000,
        &id("alice"),
        "2026-08-27T00:00:00Z",
        vec![share(&id("alice"), 9000)],
    );
    assert!(can_delete_expense(&dinner, &id("bob"), true));
}

#[test]
fn a_non_payer_non_admin_member_cannot_delete_the_expense() {
    let dinner = expense(
        "e1",
        "USD",
        9000,
        &id("alice"),
        "2026-08-27T00:00:00Z",
        vec![share(&id("alice"), 9000)],
    );
    assert!(!can_delete_expense(&dinner, &id("carol"), false));
}

#[test]
fn the_member_who_recorded_the_settlement_can_delete_it() {
    let paid = settlement("s1", &id("bob"), &id("alice"), 2000, "2026-08-27T00:00:00Z");
    assert!(can_delete_settlement(&paid, &id("bob"), false));
}

#[test]
fn a_group_admin_can_delete_someone_elses_settlement() {
    let paid = settlement("s1", &id("bob"), &id("alice"), 2000, "2026-08-27T00:00:00Z");
    assert!(can_delete_settlement(&paid, &id("carol"), true));
}

#[test]
fn a_non_recorder_non_admin_member_cannot_delete_the_settlement() {
    let paid = settlement("s1", &id("bob"), &id("alice"), 2000, "2026-08-27T00:00:00Z");
    assert!(!can_delete_settlement(&paid, &id("carol"), false));
}
