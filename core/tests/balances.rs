mod common;

use common::*;
use indexmap::IndexMap;
use split_core::compute_balances;

#[test]
fn nets_balances_across_multiple_expenses_and_a_partial_settlement() {
    let (alice, bob, carol) = (id("alice"), id("bob"), id("carol"));
    let dinner = expense(
        "e1",
        "USD",
        9000,
        &alice,
        "2026-08-27T00:00:00Z",
        vec![share(&alice, 3000), share(&bob, 3000), share(&carol, 3000)],
    );
    let coffee = expense(
        "e2",
        "USD",
        3000,
        &bob,
        "2026-08-27T00:00:00Z",
        vec![share(&bob, 1500), share(&carol, 1500)],
    );
    let paid = settlement("s1", &carol, &alice, 2000, "2026-08-27T00:00:00Z");

    let balances = compute_balances("USD", &[dinner, coffee], &[paid]);

    assert_eq!(balances, IndexMap::from([(alice, 4000), (bob, -1500), (carol, -2500)]));
}

#[test]
fn excludes_soft_deleted_expenses_from_the_balance() {
    let (alice, bob, carol) = (id("alice"), id("bob"), id("carol"));
    let dinner = expense(
        "e1",
        "USD",
        9000,
        &alice,
        "2026-08-27T00:00:00Z",
        vec![share(&alice, 3000), share(&bob, 3000), share(&carol, 3000)],
    );
    let mut deleted_coffee = expense(
        "e2",
        "USD",
        3000,
        &bob,
        "2026-08-27T00:00:00Z",
        vec![share(&bob, 1500), share(&carol, 1500)],
    );
    deleted_coffee.deleted_at = Some(at("2026-08-27T01:00:00Z"));

    let balances = compute_balances("USD", &[dinner, deleted_coffee], &[]);

    assert_eq!(balances, IndexMap::from([(alice, 6000), (bob, -3000), (carol, -3000)]));
}

#[test]
fn excludes_soft_deleted_settlements_from_the_balance() {
    let (alice, bob) = (id("alice"), id("bob"));
    let mut paid = settlement("s1", &bob, &alice, 2000, "2026-08-27T00:00:00Z");
    paid.deleted_at = Some(at("2026-08-27T01:00:00Z"));

    assert!(compute_balances("USD", &[], &[paid]).is_empty());
}

#[test]
fn keeps_members_in_the_order_they_first_appear() {
    let (alice, bob) = (id("alice"), id("bob"));
    let lunch = expense(
        "e1",
        "USD",
        1000,
        &bob,
        "2026-08-27T00:00:00Z",
        vec![share(&alice, 1000)],
    );

    let order: Vec<_> = compute_balances("USD", &[lunch], &[]).into_keys().collect();

    assert_eq!(order, vec![bob, alice]);
}
