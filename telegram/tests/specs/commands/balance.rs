use split_telegram::commands::BalanceCommand;

use super::{context, sent};
use crate::support::{World, expense, settlement};

fn command(w: &World) -> BalanceCommand {
    BalanceCommand::new(
        w.group_repository.clone(),
        w.member_repository.clone(),
        w.expense_repository.clone(),
        w.settlement_repository.clone(),
        w.platform_directory.clone(),
        w.api.clone(),
    )
}

#[test]
fn shows_what_the_viewer_owes_and_is_owed() {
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
        vec![sent("Balances:\n\nYou owe @alice 30.00 USD")]
    );
}

#[test]
fn says_everyones_settled_up_when_there_are_no_expenses() {
    let w = World::new();
    let alice = w.member("1", Some("alice"), "Alice");
    let group = w.group("-100001");

    command(&w).handle(&context(&alice, "1", &group, "")).unwrap();

    assert_eq!(w.api.sent_messages(), vec![sent("You're all settled up!")]);
}

#[test]
fn nets_balances_across_multiple_expenses_instead_of_showing_the_last_one() {
    let w = World::new();
    let alice = w.member("1", Some("alice"), "Alice");
    let bob = w.member("2", Some("bob"), "Bob");
    let group = w.group("-100001");
    w.joined(&group, &[alice.clone(), bob.clone()]);
    // Alice pays $60 for dinner, split evenly: Bob owes Alice $30.
    w.add_expense(
        expense("e1", &group, &alice, 6000, "2026-08-28T00:00:00Z")
            .share(&alice, 3000)
            .share(&bob, 3000)
            .build(),
    );
    // Bob pays $20 for coffee, split evenly: net, Bob still owes Alice $20.
    w.add_expense(
        expense("e2", &group, &bob, 2000, "2026-08-29T00:00:00Z")
            .description("coffee")
            .share(&alice, 1000)
            .share(&bob, 1000)
            .build(),
    );

    command(&w).handle(&context(&bob, "2", &group, "")).unwrap();

    assert_eq!(
        w.api.sent_messages(),
        vec![sent("Balances:\n\nYou owe @alice 20.00 USD")]
    );
}

#[test]
fn simplifies_crisscrossing_debts_across_three_people_to_each_viewers_single_net_position() {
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
    // Cancels the Alice<->Bob $10 IOU entirely, leaving only Carol owing $10 to each of Alice and Bob.
    w.add_expense(
        expense("e2", &group, &bob, 3000, "2026-08-29T00:00:00Z")
            .description("drinks")
            .share(&alice, 1000)
            .share(&bob, 1000)
            .share(&carol, 1000)
            .build(),
    );

    command(&w).handle(&context(&alice, "1", &group, "")).unwrap();
    command(&w).handle(&context(&bob, "2", &group, "")).unwrap();
    command(&w).handle(&context(&carol, "3", &group, "")).unwrap();

    assert_eq!(
        w.api.sent_messages(),
        vec![
            sent("Balances:\n\n@carol owes you 10.00 USD"),
            sent("Balances:\n\n@carol owes you 10.00 USD"),
            sent("Balances:\n\nYou owe @alice 10.00 USD\nYou owe @bob 10.00 USD"),
        ]
    );
}

#[test]
fn shows_every_currency_the_viewer_has_a_stake_in_and_skips_one_thats_already_settled_up() {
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

    command(&w).handle(&context(&bob, "2", &group, "")).unwrap();

    assert_eq!(
        w.api.sent_messages(),
        vec![sent("Balances:\n\nYou owe @alice 30.00 USD")]
    );
}

#[test]
fn fails_when_the_group_doesnt_exist() {
    let w = World::new();
    let alice = w.member("1", Some("alice"), "Alice");

    let error = command(&w)
        .handle(&context(&alice, "1", &split_core::GroupId::new("nope"), ""))
        .unwrap_err();

    assert_eq!(error.to_string(), "Group GroupId(value=nope) not found");
    assert!(w.api.sent_messages().is_empty());
}
