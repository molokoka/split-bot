use split_core::SplitType;
use split_telegram::api::{InputRichMessage, RichBlock, RichBlockTableCell};
use split_telegram::commands::ExpensesCommand;

use super::context;
use crate::support::{World, blocks_of, expense};

fn command(w: &World) -> ExpensesCommand {
    ExpensesCommand::new(
        w.group_repository.clone(),
        w.member_repository.clone(),
        w.expense_repository.clone(),
        w.platform_directory.clone(),
        w.api.clone(),
        w.split_state_store.clone(),
    )
}

fn rows_of_the_only_rich_message(w: &World) -> Vec<Vec<String>> {
    let sent = w.api.sent_rich_messages();
    assert_eq!(sent.len(), 1);
    match blocks_of(&sent[0].1) {
        [RichBlock::Table(table)] => table
            .cells
            .iter()
            .skip(1)
            .map(|row| row.iter().map(|it| it.text.clone()).collect())
            .collect(),
        other => panic!("expected a single table, got {other:?}"),
    }
}

#[test]
fn lists_active_expenses_oldest_first_capped_at_the_10_most_recent_naming_who_paid_and_who_participated_by_username() {
    let w = World::new();
    let alice = w.member("1", Some("alice"), "Alice");
    let bobby = w.member("2", Some("bobby"), "Bob");
    let group = w.group("-100001");
    w.joined(&group, &[alice.clone(), bobby.clone()]);
    w.add_expense(
        expense("newer1234567890", &group, &bobby, 2000, "2026-08-28T00:00:00Z")
            .share(&alice, 1000)
            .share(&bobby, 1000)
            .build(),
    );
    w.add_expense(
        expense("older1234567890", &group, &alice, 1000, "2026-08-27T00:00:00Z")
            .description("lunch")
            .share(&alice, 1000)
            .build(),
    );

    command(&w).handle(&context(&alice, "1", &group, "")).unwrap();

    assert_eq!(
        w.api.sent_rich_messages(),
        vec![(
            -100,
            InputRichMessage::table(
                vec![
                    vec![
                        RichBlockTableCell::header("Expense"),
                        RichBlockTableCell::header("Split")
                    ],
                    vec![
                        RichBlockTableCell::new("lunch\n10.00 USD · paid by @alice\nolder123 · 2026-08-27"),
                        RichBlockTableCell::new("equally:\n@alice 10.00 USD"),
                    ],
                    vec![
                        RichBlockTableCell::new("dinner\n20.00 USD · paid by @bobby\nnewer123 · 2026-08-28"),
                        RichBlockTableCell::new("equally:\n@alice 10.00 USD\n@bobby 10.00 USD"),
                    ],
                ],
                Some("Last 10 expenses:"),
            )
        )]
    );
}

#[test]
fn keeps_only_the_10_most_recent_expenses() {
    let w = World::new();
    let alice = w.member("1", Some("alice"), "Alice");
    let group = w.group("-100001");
    w.joined(&group, std::slice::from_ref(&alice));
    for day in 10..=21 {
        w.add_expense(
            expense(
                &format!("e{day}"),
                &group,
                &alice,
                100,
                &format!("2026-08-{day}T00:00:00Z"),
            )
            .description(&format!("day {day}"))
            .share(&alice, 100)
            .build(),
        );
    }

    command(&w).handle(&context(&alice, "1", &group, "")).unwrap();

    let rows = rows_of_the_only_rich_message(&w);
    assert_eq!(rows.len(), 10);
    assert!(rows[0][0].starts_with("day 12\n"));
    assert!(rows[9][0].starts_with("day 21\n"));
}

#[test]
fn shows_the_real_per_person_breakdown_for_exact_and_shares_splits_not_just_equal() {
    let w = World::new();
    let alice = w.member("1", Some("alice"), "Alice");
    let bobby = w.member("2", Some("bobby"), "Bob");
    let group = w.group("-100001");
    w.joined(&group, &[alice.clone(), bobby.clone()]);
    w.add_expense(
        expense("aaaa1234567890", &group, &alice, 10000, "2026-08-28T00:00:00Z")
            .description("rent")
            .split_type(SplitType::Exact)
            .share(&alice, 6000)
            .share(&bobby, 4000)
            .build(),
    );
    w.add_expense(
        expense("bbbb1234567890", &group, &bobby, 9000, "2026-08-29T00:00:00Z")
            .description("utilities")
            .split_type(SplitType::Shares)
            .share(&alice, 3000)
            .share(&bobby, 6000)
            .build(),
    );

    command(&w).handle(&context(&alice, "1", &group, "")).unwrap();

    assert_eq!(
        rows_of_the_only_rich_message(&w),
        vec![
            vec![
                "rent\n100.00 USD · paid by @alice\naaaa1234 · 2026-08-28",
                "by exact amounts:\n@alice 60.00 USD\n@bobby 40.00 USD"
            ],
            vec![
                "utilities\n90.00 USD · paid by @bobby\nbbbb1234 · 2026-08-29",
                "by shares:\n@alice 30.00 USD\n@bobby 60.00 USD"
            ],
        ]
    );
}

#[test]
fn falls_back_to_the_display_name_for_a_member_with_no_known_username() {
    let w = World::new();
    let alice = w.member("1", None, "Alice");
    let group = w.group("-100001");
    w.joined(&group, std::slice::from_ref(&alice));
    w.add_expense(
        expense("aaaa1234567890", &group, &alice, 500, "2026-08-28T00:00:00Z")
            .description("coffee")
            .share(&alice, 500)
            .build(),
    );

    command(&w).handle(&context(&alice, "1", &group, "")).unwrap();

    assert_eq!(
        rows_of_the_only_rich_message(&w),
        vec![vec![
            "coffee\n5.00 USD · paid by Alice\naaaa1234 · 2026-08-28",
            "equally:\nAlice 5.00 USD"
        ]]
    );
}

#[test]
fn includes_expenses_logged_in_a_currency_other_than_the_groups_default() {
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

    command(&w).handle(&context(&alice, "1", &group, "")).unwrap();

    assert_eq!(
        rows_of_the_only_rich_message(&w),
        vec![vec![
            "hotel\n120.00 EUR · paid by @alice\neur12345 · 2026-08-28",
            "equally:\n@alice 120.00 EUR"
        ]]
    );
}

#[test]
fn explains_theres_nothing_yet() {
    let w = World::new();
    let alice = w.member("1", Some("alice"), "Alice");
    let group = w.group("-100001");

    command(&w).handle(&context(&alice, "1", &group, "")).unwrap();

    assert_eq!(
        w.api.sent_rich_messages(),
        vec![(
            -100,
            InputRichMessage::paragraph("No expenses yet — use /split to log one.")
        )]
    );
}

#[test]
fn expenses_pending_lists_an_open_split_showing_who_still_owes_an_answer() {
    let w = World::new();
    w.alice_and_bobby_in_group();

    w.split("alice", "90 dinner @bobby");
    w.tap("alice", "Exact", None);
    w.expenses_pending("alice");

    assert_eq!(
        w.chat_tail(2),
        "[alice] /expenses pending
#4 bot:
     | Split     | Status   |
     | dinner    | @alice — |
     | 90.00 USD | @bobby — |
     [Enter your amount — dinner]"
    );
}

#[test]
fn expenses_pending_still_lists_a_flow_whose_amounts_are_all_in_until_someone_confirms_it() {
    let w = World::new();
    w.alice_and_bobby_in_group();

    w.split("alice", "90 dinner @bobby");
    w.tap("alice", "Exact", None);
    w.reply_to_prompt("alice", "50");
    w.reply_to_prompt("alice", "40");
    w.expenses_pending("bobby");

    assert_eq!(
        w.chat_tail(2),
        "[bobby] /expenses pending
#7 bot:
     | Split     | Status           |
     | dinner    | @alice 50.00 USD |
     | 90.00 USD | @bobby 40.00 USD |
     [Enter your amount — dinner]"
    );
}

#[test]
fn expenses_pending_says_so_when_nothing_is_open() {
    let w = World::new();
    w.alice_and_bobby_in_group();

    w.expenses_pending("alice");

    assert_eq!(w.chat(), "[alice] /expenses pending\n#1 bot:\n     No pending splits.");
}

#[test]
fn expenses_pending_drops_a_flow_once_its_been_confirmed() {
    let w = World::new();
    w.alice_and_bobby_in_group();

    w.split("alice", "90 dinner @bobby");
    w.tap("alice", "Exact", None);
    w.reply_to_prompt("alice", "50");
    w.reply_to_prompt("alice", "40");
    w.tap("alice", "Confirm", None);
    w.expenses_pending("alice");

    assert_eq!(
        w.chat_tail(2),
        "[alice] /expenses pending\n#7 bot:\n     No pending splits."
    );
}
