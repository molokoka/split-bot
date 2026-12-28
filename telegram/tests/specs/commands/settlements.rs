use split_telegram::api::{InputRichMessage, RichBlock, RichBlockTableCell};
use split_telegram::commands::SettlementsCommand;

use super::context;
use crate::support::{World, blocks_of, settlement};

fn command(w: &World) -> SettlementsCommand {
    SettlementsCommand::new(
        w.group_repository.clone(),
        w.member_repository.clone(),
        w.settlement_repository.clone(),
        w.platform_directory.clone(),
        w.api.clone(),
    )
}

fn second_row(w: &World) -> Vec<String> {
    let sent = w.api.sent_rich_messages();
    assert_eq!(sent.len(), 1);
    let RichBlock::Table(table) = &blocks_of(&sent[0].1)[0] else {
        panic!("expected a table")
    };
    table.cells[1].iter().map(|it| it.text.clone()).collect()
}

#[test]
fn lists_active_settlements_oldest_first_capped_at_the_10_most_recent_naming_who_paid_by_username() {
    let w = World::new();
    let alice = w.member("1", Some("alice"), "Alice");
    let bobby = w.member("2", Some("bobby"), "Bob");
    let group = w.group("-100001");
    w.joined(&group, &[alice.clone(), bobby.clone()]);
    w.add_settlement(settlement(
        "newer1234567890",
        &group,
        &bobby,
        &alice,
        2000,
        "USD",
        "2026-08-28T00:00:00Z",
    ));
    w.add_settlement(settlement(
        "older1234567890",
        &group,
        &alice,
        &bobby,
        1000,
        "USD",
        "2026-08-27T00:00:00Z",
    ));

    command(&w).handle(&context(&alice, "1", &group, "")).unwrap();

    let cell = RichBlockTableCell::new;
    assert_eq!(
        w.api.sent_rich_messages(),
        vec![(
            -100,
            InputRichMessage::table(
                vec![
                    ["Date", "From", "To", "Amount"]
                        .into_iter()
                        .map(RichBlockTableCell::header)
                        .collect(),
                    vec![cell("2026-08-27"), cell("@alice"), cell("@bobby"), cell("10.00 USD")],
                    vec![cell("2026-08-28"), cell("@bobby"), cell("@alice"), cell("20.00 USD")],
                ],
                Some("Last 10 settlements:"),
            )
        )]
    );
}

#[test]
fn falls_back_to_the_display_name_for_a_member_with_no_known_username() {
    let w = World::new();
    let alice = w.member("1", None, "Alice");
    let bobby = w.member("2", Some("bobby"), "Bob");
    let group = w.group("-100001");
    w.joined(&group, &[alice.clone(), bobby.clone()]);
    w.add_settlement(settlement(
        "aaaa1234567890",
        &group,
        &alice,
        &bobby,
        500,
        "USD",
        "2026-08-28T00:00:00Z",
    ));

    command(&w).handle(&context(&alice, "1", &group, "")).unwrap();

    assert_eq!(second_row(&w), vec!["2026-08-28", "Alice", "@bobby", "5.00 USD"]);
}

#[test]
fn includes_settlements_recorded_in_a_currency_other_than_the_groups_default() {
    let w = World::new();
    let alice = w.member("1", Some("alice"), "Alice");
    let bobby = w.member("2", Some("bobby"), "Bob");
    let group = w.group("-100001");
    w.joined(&group, &[alice.clone(), bobby.clone()]);
    w.add_settlement(settlement(
        "eur1234567890",
        &group,
        &alice,
        &bobby,
        800,
        "EUR",
        "2026-08-28T00:00:00Z",
    ));

    command(&w).handle(&context(&alice, "1", &group, "")).unwrap();

    assert_eq!(second_row(&w), vec!["2026-08-28", "@alice", "@bobby", "8.00 EUR"]);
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
            InputRichMessage::paragraph("No settlements recorded yet — use /settle to log one.")
        )]
    );
}
