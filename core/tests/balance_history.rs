mod common;

use common::*;
use indexmap::IndexMap;
use split_core::{BalanceHistoryEvent, compute_balance_history, compute_balance_history_all, create_settlement};
use split_core::{GroupId, SettlementId};

#[test]
fn tracks_each_members_running_balance_after_every_expense_and_settlement_oldest_first() {
    let (alice, bob) = (id("alice"), id("bob"));
    let dinner = expense(
        "e1",
        "USD",
        9000,
        &alice,
        "2026-08-27T00:00:00Z",
        vec![share(&alice, 4500), share(&bob, 4500)],
    );
    let paid = create_settlement(
        SettlementId::new("s1"),
        GroupId::new("g1"),
        "USD".to_string(),
        bob.clone(),
        alice.clone(),
        4500,
        bob.clone(),
        at("2026-08-28T00:00:00Z"),
    )
    .unwrap();

    let history = compute_balance_history("USD", std::slice::from_ref(&dinner), std::slice::from_ref(&paid));

    assert_eq!(
        history,
        vec![
            BalanceHistoryEvent::Expense {
                expense: dinner,
                balances_after: IndexMap::from([(alice.clone(), 4500), (bob.clone(), -4500)]),
            },
            BalanceHistoryEvent::Settlement {
                settlement: paid,
                balances_after: IndexMap::from([(alice, 0), (bob, 0)]),
            },
        ]
    );
}

#[test]
fn orders_events_chronologically_regardless_of_input_order() {
    let (alice, bob) = (id("alice"), id("bob"));
    let older = expense(
        "e1",
        "USD",
        1000,
        &alice,
        "2026-08-27T00:00:00Z",
        vec![share(&alice, 1000)],
    );
    let newer = expense("e2", "USD", 2000, &bob, "2026-08-28T00:00:00Z", vec![share(&bob, 2000)]);

    let history = compute_balance_history("USD", &[newer.clone(), older.clone()], &[]);

    let times: Vec<_> = history.iter().map(|it| it.created_at()).collect();
    assert_eq!(times, vec![older.created_at, newer.created_at]);
}

#[test]
fn ignores_expenses_and_settlements_in_a_different_currency() {
    let alice = id("alice");
    let eur = expense(
        "e1",
        "EUR",
        1000,
        &alice,
        "2026-08-27T00:00:00Z",
        vec![share(&alice, 1000)],
    );

    assert!(compute_balance_history("USD", &[eur], &[]).is_empty());
}

#[test]
fn ignores_soft_deleted_expenses_and_settlements() {
    let alice = id("alice");
    let mut deleted = expense(
        "e1",
        "USD",
        1000,
        &alice,
        "2026-08-27T00:00:00Z",
        vec![share(&alice, 1000)],
    );
    deleted.deleted_at = Some(at("2026-08-27T01:00:00Z"));

    assert!(compute_balance_history("USD", &[deleted], &[]).is_empty());
}

#[test]
fn the_all_currencies_overload_merges_each_currencys_independent_ledger_sorted_chronologically() {
    let (alice, bob) = (id("alice"), id("bob"));
    let dinner = expense(
        "e1",
        "USD",
        9000,
        &alice,
        "2026-08-27T00:00:00Z",
        vec![share(&alice, 4500), share(&bob, 4500)],
    );
    let taxi = expense(
        "e2",
        "EUR",
        2000,
        &bob,
        "2026-08-27T12:00:00Z",
        vec![share(&alice, 1000), share(&bob, 1000)],
    );

    let history = compute_balance_history_all(&[dinner.clone(), taxi.clone()], &[]);

    assert_eq!(
        history,
        vec![
            BalanceHistoryEvent::Expense {
                expense: dinner,
                balances_after: IndexMap::from([(alice.clone(), 4500), (bob.clone(), -4500)]),
            },
            BalanceHistoryEvent::Expense {
                expense: taxi,
                balances_after: IndexMap::from([(bob, 1000), (alice, -1000)]),
            },
        ]
    );
}
