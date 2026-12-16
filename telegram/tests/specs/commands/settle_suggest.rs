use split_telegram::commands::SettleSuggestCommand;

use super::{context, sent};
use crate::support::{World, expense, settlement};

fn command(w: &World) -> SettleSuggestCommand {
    SettleSuggestCommand::new(
        w.group_repository.clone(),
        w.member_repository.clone(),
        w.expense_repository.clone(),
        w.settlement_repository.clone(),
        w.platform_directory.clone(),
        w.api.clone(),
    )
}

#[test]
fn suggests_the_minimal_set_of_payments_to_settle_the_group() {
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

    command(&w).handle(&context(&alice, "1", &group, "")).unwrap();

    assert_eq!(
        w.api.sent_messages(),
        vec![sent("Suggested settlements:\n\n@bob to pay @alice 30.00 USD")]
    );
}

#[test]
fn says_everyones_settled_up_when_theres_nothing_to_do() {
    let w = World::new();
    let alice = w.member("1", Some("alice"), "Alice");
    let group = w.group("-100001");

    command(&w).handle(&context(&alice, "1", &group, "")).unwrap();

    assert_eq!(
        w.api.sent_messages(),
        vec![sent("Everyone's settled up — nothing to do!")]
    );
}

#[test]
fn simplifies_crisscrossing_debts_across_three_people_into_the_full_minimal_payment_set() {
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

    assert_eq!(
        w.api.sent_messages(),
        vec![sent(
            "Suggested settlements:\n\n@carol to pay @alice 10.00 USD\n@carol to pay @bob 10.00 USD"
        )]
    );
}

#[test]
fn suggests_a_payment_for_every_currency_still_owed_skipping_one_thats_already_settled() {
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
        vec![sent("Suggested settlements:\n\n@bob to pay @alice 30.00 USD")]
    );
}
