use split_core::ExpenseRepository;
use split_telegram::api::{TgChatMember, TgUser};
use split_telegram::commands::DeleteExpenseCommand;

use super::{context, sent};
use crate::support::{World, expense};

fn command(w: &World) -> DeleteExpenseCommand {
    DeleteExpenseCommand::new(w.group_repository.clone(), w.expense_repository.clone(), w.api.clone())
}

#[test]
fn the_payer_can_delete_their_own_expense() {
    let w = World::new();
    let alice = w.member("1", Some("alice"), "Alice");
    let group = w.group("-100001");
    w.joined(&group, std::slice::from_ref(&alice));
    w.add_expense(
        expense("abcdef1234567890", &group, &alice, 9000, "2026-08-28T00:00:00Z")
            .share(&alice, 9000)
            .build(),
    );

    command(&w).handle(&context(&alice, "1", &group, "abcdef12")).unwrap();

    assert!(w.expense_repository.list_active(&group).unwrap().is_empty());
    assert_eq!(
        w.api.sent_messages(),
        vec![sent("Expense deleted:\n\n\"dinner\" (90.00 USD).")]
    );
}

#[test]
fn a_non_payer_non_admin_cannot_delete_the_expense() {
    let w = World::new();
    let alice = w.member("1", Some("alice"), "Alice");
    let bobby = w.member("2", Some("bobby"), "Bob");
    let group = w.group("-100001");
    w.joined(&group, &[alice.clone(), bobby.clone()]);
    w.add_expense(
        expense("abcdef1234567890", &group, &alice, 9000, "2026-08-28T00:00:00Z")
            .share(&alice, 9000)
            .build(),
    );

    command(&w).handle(&context(&bobby, "2", &group, "abcdef12")).unwrap();

    assert_eq!(w.expense_repository.list_active(&group).unwrap().len(), 1);
    assert_eq!(
        w.api.sent_messages(),
        vec![sent("Only the payer or a group admin can delete this expense.")]
    );
}

#[test]
fn a_group_admin_can_delete_someone_elses_expense() {
    let w = World::new();
    let alice = w.member("1", Some("alice"), "Alice");
    let bobby = w.member("2", Some("bobby"), "Bob");
    let group = w.group("-100001");
    w.joined(&group, &[alice.clone(), bobby.clone()]);
    w.add_expense(
        expense("abcdef1234567890", &group, &alice, 9000, "2026-08-28T00:00:00Z")
            .share(&alice, 9000)
            .build(),
    );
    *w.api.chat_administrators.borrow_mut() = vec![TgChatMember {
        status: "administrator".into(),
        user: TgUser {
            id: 2,
            first_name: "Bob".into(),
            username: None,
        },
    }];

    command(&w).handle(&context(&bobby, "2", &group, "abcdef12")).unwrap();

    assert!(w.expense_repository.list_active(&group).unwrap().is_empty());
}

#[test]
fn can_find_and_delete_an_expense_logged_in_a_currency_other_than_the_groups_default() {
    let w = World::new();
    let alice = w.member("1", Some("alice"), "Alice");
    let group = w.group("-100001");
    w.joined(&group, std::slice::from_ref(&alice));
    w.add_expense(
        expense("eur1234567890", &group, &alice, 12000, "2026-08-28T00:00:00Z")
            .currency("EUR")
            .description("hotel")
            .share(&alice, 12000)
            .build(),
    );

    command(&w).handle(&context(&alice, "1", &group, "eur12345")).unwrap();

    assert!(w.expense_repository.list_active(&group).unwrap().is_empty());
    assert_eq!(
        w.api.sent_messages(),
        vec![sent("Expense deleted:\n\n\"hotel\" (120.00 EUR).")]
    );
}

#[test]
fn matches_the_id_prefix_ignoring_case() {
    let w = World::new();
    let alice = w.member("1", Some("alice"), "Alice");
    let group = w.group("-100001");
    w.joined(&group, std::slice::from_ref(&alice));
    w.add_expense(
        expense("abcdef1234567890", &group, &alice, 9000, "2026-08-28T00:00:00Z")
            .share(&alice, 9000)
            .build(),
    );

    command(&w).handle(&context(&alice, "1", &group, "ABCDEF12")).unwrap();

    assert!(w.expense_repository.list_active(&group).unwrap().is_empty());
}

#[test]
fn replies_when_no_expense_matches_the_given_id() {
    let w = World::new();
    let alice = w.member("1", Some("alice"), "Alice");
    let group = w.group("-100001");

    command(&w).handle(&context(&alice, "1", &group, "zzzzzzzz")).unwrap();

    assert_eq!(
        w.api.sent_messages(),
        vec![sent("No active expense found matching \"zzzzzzzz\" — check /expenses.")]
    );
}

#[test]
fn escapes_the_id_it_couldnt_find() {
    let w = World::new();
    let alice = w.member("1", Some("alice"), "Alice");
    let group = w.group("-100001");

    command(&w).handle(&context(&alice, "1", &group, "<b>")).unwrap();

    assert_eq!(
        w.api.sent_messages(),
        vec![sent(
            "No active expense found matching \"&lt;b&gt;\" — check /expenses."
        )]
    );
}

#[test]
fn asks_for_an_id_when_none_is_given() {
    let w = World::new();
    let alice = w.member("1", Some("alice"), "Alice");
    let group = w.group("-100001");

    command(&w).handle(&context(&alice, "1", &group, "  ")).unwrap();

    assert_eq!(
        w.api.sent_messages(),
        vec![sent("Usage: /delete <code>id</code> (see /expenses for ids)")]
    );
}
