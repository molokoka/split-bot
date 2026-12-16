mod common;

use common::*;
use indexmap::IndexMap;
use split_core::{ExactSplitMismatch, resolve_equal_split, resolve_exact_split, resolve_shares_split};

#[test]
fn equal_split_divides_evenly_among_all_participants() {
    let (alice, bob, carol) = (id("alice"), id("bob"), id("carol"));

    let shares = resolve_equal_split(9000, &alice, &[alice.clone(), bob.clone(), carol.clone()]);

    assert_eq!(
        shares,
        vec![share(&alice, 3000), share(&bob, 3000), share(&carol, 3000)]
    );
}

#[test]
fn equal_split_rounds_down_per_share_and_gives_leftover_cents_to_the_payer() {
    let (alice, bob, carol) = (id("alice"), id("bob"), id("carol"));

    let shares = resolve_equal_split(1000, &alice, &[alice.clone(), bob.clone(), carol.clone()]);

    assert_eq!(shares, vec![share(&alice, 334), share(&bob, 333), share(&carol, 333)]);
    assert_eq!(shares.iter().map(|it| it.share_amount).sum::<i64>(), 1000);
}

#[test]
fn exact_split_assigns_exactly_the_entered_amounts() {
    let (alice, bob) = (id("alice"), id("bob"));

    let shares = resolve_exact_split(9000, &IndexMap::from([(alice.clone(), 5000), (bob.clone(), 4000)]));

    assert_eq!(shares, Ok(vec![share(&alice, 5000), share(&bob, 4000)]));
}

#[test]
fn exact_split_rejects_entered_amounts_that_dont_sum_to_the_total() {
    let (alice, bob) = (id("alice"), id("bob"));

    let error = resolve_exact_split(9000, &IndexMap::from([(alice, 5000), (bob, 3000)])).unwrap_err();

    assert_eq!(
        error.to_string(),
        "Exact split amounts sum to 80.00 but expense total is 90.00"
    );
}

#[test]
fn exact_split_names_an_empty_sum_as_a_bare_zero() {
    let error = resolve_exact_split(9000, &IndexMap::new()).unwrap_err();

    assert_eq!(
        error,
        ExactSplitMismatch {
            total: None,
            amount: 9000
        }
    );
    assert_eq!(
        error.to_string(),
        "Exact split amounts sum to 0 but expense total is 90.00"
    );
}

#[test]
fn shares_split_divides_proportionally_to_each_members_share_count() {
    let (alice, bob) = (id("alice"), id("bob"));

    let shares = resolve_shares_split(9000, &alice, &IndexMap::from([(alice.clone(), 2), (bob.clone(), 1)]));

    assert_eq!(shares, vec![share(&alice, 6000), share(&bob, 3000)]);
}
