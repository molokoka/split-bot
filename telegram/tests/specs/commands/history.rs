use split_telegram::api::{InputRichMessage, RichBlock, RichBlockTableCell};
use split_telegram::commands::HistoryCommand;

use super::context;
use crate::support::{World, blocks_of, expense, settlement};

fn command(w: &World) -> HistoryCommand {
    HistoryCommand::new(
        w.group_repository.clone(),
        w.member_repository.clone(),
        w.expense_repository.clone(),
        w.settlement_repository.clone(),
        w.platform_directory.clone(),
        w.api.clone(),
    )
}

#[test]
fn shows_each_members_running_balance_after_every_split_and_settlement_oldest_first() {
    let w = World::new();
    let alice = w.member("1", Some("alice"), "Alice");
    let bob = w.member("2", Some("bob"), "Bob");
    let group = w.group("-100001");
    w.joined(&group, &[alice.clone(), bob.clone()]);
    w.add_expense(
        expense("e1", &group, &alice, 9000, "2026-08-27T00:00:00Z")
            .share(&alice, 4500)
            .share(&bob, 4500)
            .build(),
    );
    w.add_settlement(settlement(
        "s1",
        &group,
        &bob,
        &alice,
        4500,
        "USD",
        "2026-08-28T00:00:00Z",
    ));

    command(&w).handle(&context(&alice, "1", &group, "")).unwrap();

    assert_eq!(
        w.api.sent_rich_messages(),
        vec![(
            -100,
            InputRichMessage::table(
                vec![
                    vec![
                        RichBlockTableCell::header("Event"),
                        RichBlockTableCell::header("Balances")
                    ],
                    vec![
                        RichBlockTableCell::new("2026-08-27 · dinner — @alice paid 90.00 USD"),
                        RichBlockTableCell::new("@bob owes @alice 45.00 USD"),
                    ],
                    vec![
                        RichBlockTableCell::new("2026-08-28 · @bob paid @alice 45.00 USD"),
                        RichBlockTableCell::new("Everyone's settled up in USD"),
                    ],
                ],
                Some("Last 20 events:"),
            )
        )]
    );
}

#[test]
fn tracks_each_currency_as_an_independent_ledger_interleaved_chronologically() {
    let w = World::new();
    let alice = w.member("1", Some("alice"), "Alice");
    let bob = w.member("2", Some("bob"), "Bob");
    let group = w.group("-100001");
    w.joined(&group, &[alice.clone(), bob.clone()]);
    w.add_expense(
        expense("e1", &group, &alice, 9000, "2026-08-27T00:00:00Z")
            .share(&alice, 4500)
            .share(&bob, 4500)
            .build(),
    );
    w.add_expense(
        expense("e2", &group, &bob, 2000, "2026-08-27T12:00:00Z")
            .currency("EUR")
            .description("taxi")
            .share(&alice, 1000)
            .share(&bob, 1000)
            .build(),
    );

    command(&w).handle(&context(&alice, "1", &group, "")).unwrap();

    let sent = w.api.sent_rich_messages();
    let RichBlock::Table(table) = &blocks_of(&sent[0].1)[0] else {
        panic!("expected a table")
    };
    let rows: Vec<Vec<String>> = table
        .cells
        .iter()
        .skip(1)
        .map(|row| row.iter().map(|it| it.text.clone()).collect())
        .collect();
    assert_eq!(
        rows,
        vec![
            vec![
                "2026-08-27 · dinner — @alice paid 90.00 USD",
                "@bob owes @alice 45.00 USD"
            ],
            vec!["2026-08-27 · taxi — @bob paid 20.00 EUR", "@alice owes @bob 10.00 EUR"],
        ]
    );
}

#[test]
fn keeps_only_the_last_20_events() {
    let w = World::new();
    let alice = w.member("1", Some("alice"), "Alice");
    let group = w.group("-100001");
    w.joined(&group, std::slice::from_ref(&alice));
    for day in 1..=22 {
        w.add_expense(
            expense(
                &format!("e{day}"),
                &group,
                &alice,
                100,
                &format!("2026-08-{day:02}T00:00:00Z"),
            )
            .description(&format!("day {day}"))
            .share(&alice, 100)
            .build(),
        );
    }

    command(&w).handle(&context(&alice, "1", &group, "")).unwrap();

    let sent = w.api.sent_rich_messages();
    let RichBlock::Table(table) = &blocks_of(&sent[0].1)[0] else {
        panic!("expected a table")
    };
    assert_eq!(table.cells.len(), 21);
    assert_eq!(table.cells[1][0].text, "2026-08-03 · day 3 — @alice paid 1.00 USD");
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
            InputRichMessage::paragraph("No history yet — use /split or /settle to get started.")
        )]
    );
}
