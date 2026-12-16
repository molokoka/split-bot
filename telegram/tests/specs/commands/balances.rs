use split_core::SplitType;
use split_telegram::commands::BalancesCommand;

use super::{context, sent};
use crate::support::{World, expense, settlement};

fn command(w: &World) -> BalancesCommand {
    BalancesCommand::new(
        w.group_repository.clone(),
        w.member_repository.clone(),
        w.expense_repository.clone(),
        w.settlement_repository.clone(),
        w.platform_directory.clone(),
        w.api.clone(),
    )
}

#[test]
fn shows_every_members_debts_not_just_the_callers() {
    let w = World::new();
    let alice = w.member("1", Some("alice"), "Alice");
    let bob = w.member("2", Some("bob"), "Bob");
    let group = w.group("-100001");
    w.joined(&group, &[alice.clone(), bob.clone()]);
    w.add_expense(
        expense("e1", &group, &alice, 6000, "2026-08-28T00:00:00Z")
            .share(&alice, 3000)
            .share(&bob, 3000)
            .build(),
    );

    command(&w).handle(&context(&bob, "2", &group, "")).unwrap();

    assert_eq!(
        w.api.sent_messages(),
        vec![sent("Balances:\n\n@bob owes @alice 30.00 USD")]
    );
}

#[test]
fn says_everyones_settled_up_when_there_are_no_expenses() {
    let w = World::new();
    let alice = w.member("1", Some("alice"), "Alice");
    let group = w.group("-100001");

    command(&w).handle(&context(&alice, "1", &group, "")).unwrap();

    assert_eq!(w.api.sent_messages(), vec![sent("Everyone's settled up!")]);
}

#[test]
fn lists_every_net_payment_across_three_people_regardless_of_who_asks() {
    let w = World::new();
    let alice = w.member("1", Some("alice"), "Alice");
    let bob = w.member("2", Some("bob"), "Bob");
    let carol = w.member("3", Some("carol"), "Carol");
    let group = w.group("-100001");
    w.joined(&group, &[alice.clone(), bob.clone(), carol.clone()]);
    w.add_expense(
        expense("e1", &group, &alice, 3000, "2026-08-28T00:00:00Z")
            .share(&alice, 1000)
            .share(&bob, 1000)
            .share(&carol, 1000)
            .build(),
    );
    w.add_expense(
        expense("e2", &group, &bob, 3000, "2026-08-29T00:00:00Z")
            .description("drinks")
            .share(&alice, 1000)
            .share(&bob, 1000)
            .share(&carol, 1000)
            .build(),
    );

    command(&w).handle(&context(&alice, "1", &group, "")).unwrap();
    command(&w).handle(&context(&carol, "3", &group, "")).unwrap();

    let expected = "Balances:\n\n@carol owes @alice 10.00 USD\n@carol owes @bob 10.00 USD";
    assert_eq!(w.api.sent_messages(), vec![sent(expected), sent(expected)]);
}

#[test]
fn shows_every_currency_with_an_outstanding_balance_and_skips_one_thats_already_settled_up() {
    let w = World::new();
    let alice = w.member("1", Some("alice"), "Alice");
    let bob = w.member("2", Some("bob"), "Bob");
    let group = w.group("-100001");
    w.joined(&group, &[alice.clone(), bob.clone()]);
    w.add_expense(
        expense("e1", &group, &alice, 6000, "2026-08-28T00:00:00Z")
            .share(&alice, 3000)
            .share(&bob, 3000)
            .build(),
    );
    w.add_expense(
        expense("e2", &group, &alice, 2000, "2026-08-28T00:00:00Z")
            .currency("EUR")
            .description("taxi")
            .share(&alice, 1000)
            .share(&bob, 1000)
            .build(),
    );
    w.add_settlement(settlement(
        "s1",
        &group,
        &bob,
        &alice,
        1000,
        "EUR",
        "2026-08-29T00:00:00Z",
    ));

    command(&w).handle(&context(&alice, "1", &group, "")).unwrap();

    assert_eq!(
        w.api.sent_messages(),
        vec![sent("Balances:\n\n@bob owes @alice 30.00 USD")]
    );
}

#[test]
fn lists_three_members_balances_across_two_currencies_in_a_single_message() {
    let w = World::new();
    let alice = w.member("1", Some("alice"), "Alice");
    let bob = w.member("2", Some("bob"), "Bob");
    let carol = w.member("3", Some("carol"), "Carol");
    let group = w.group("-100001");
    w.joined(&group, &[alice.clone(), bob.clone(), carol.clone()]);
    // USD: Bob owes Alice $10, Carol owes Alice $20.
    w.add_expense(
        expense("e1", &group, &alice, 9000, "2026-08-28T00:00:00Z")
            .split_type(SplitType::Exact)
            .share(&alice, 6000)
            .share(&bob, 1000)
            .share(&carol, 2000)
            .build(),
    );
    // EUR: Bob and Carol only; Carol owes Bob €10.
    w.add_expense(
        expense("e2", &group, &bob, 3000, "2026-08-29T00:00:00Z")
            .currency("EUR")
            .description("taxi")
            .split_type(SplitType::Exact)
            .share(&bob, 2000)
            .share(&carol, 1000)
            .build(),
    );

    command(&w).handle(&context(&alice, "1", &group, "")).unwrap();

    assert_eq!(
        w.api.sent_messages(),
        vec![sent(
            "Balances:\n\n@carol owes @bob 10.00 EUR\n@carol owes @alice 20.00 USD\n@bob owes @alice 10.00 USD"
        )]
    );
}
