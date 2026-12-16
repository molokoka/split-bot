mod common;

use common::*;
use indexmap::IndexMap;
use split_core::{DebtPayment, simplify_debts};

#[test]
fn collapses_mixed_debts_into_the_minimal_set_of_payments_that_zero_out_the_group() {
    let (alice, bob, carol) = (id("alice"), id("bob"), id("carol"));
    let balances = IndexMap::from([(alice.clone(), -3000), (bob.clone(), 1000), (carol.clone(), 2000)]);

    let payments = simplify_debts(&balances);

    assert_eq!(
        payments,
        vec![
            DebtPayment {
                from: alice.clone(),
                to: carol,
                amount: 2000
            },
            DebtPayment {
                from: alice,
                to: bob,
                amount: 1000
            },
        ]
    );
}

#[test]
fn ties_keep_the_balances_order() {
    let (alice, bob, carol) = (id("alice"), id("bob"), id("carol"));
    let balances = IndexMap::from([(carol.clone(), 1000), (alice.clone(), -2000), (bob.clone(), 1000)]);

    let payments = simplify_debts(&balances);

    assert_eq!(
        payments,
        vec![
            DebtPayment {
                from: alice.clone(),
                to: carol,
                amount: 1000
            },
            DebtPayment {
                from: alice,
                to: bob,
                amount: 1000
            },
        ]
    );
}
