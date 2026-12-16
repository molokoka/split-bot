use split_core::{GroupRepository, SettlementRepository};
use split_telegram::commands::SettleCommand;

use super::{context, sent};
use crate::support::World;

fn command(w: &World) -> SettleCommand {
    SettleCommand::new(
        w.platform_directory.clone(),
        w.group_repository.clone(),
        w.settlement_repository.clone(),
        w.api.clone(),
    )
}

#[test]
fn records_a_settlement_between_the_sender_and_the_mentioned_member() {
    let w = World::new();
    let alice = w.member("1", Some("alice"), "Alice");
    let bobby = w.member("2", Some("bobby"), "Bob");
    let group = w.group("-100001");

    command(&w).handle(&context(&alice, "1", &group, "@bobby 20")).unwrap();

    let settlements = w.settlement_repository.list_active(&group).unwrap();
    assert_eq!(settlements.len(), 1);
    assert_eq!(settlements[0].from_member_id, alice);
    assert_eq!(settlements[0].to_member_id, bobby);
    assert_eq!(settlements[0].amount, 2000);
    assert_eq!(w.api.sent_messages().len(), 1);
    assert_eq!(w.api.sent_messages()[0].0, -100);
}

#[test]
fn records_the_settlement_under_the_groups_currency_not_a_hardcoded_one() {
    let w = World::new();
    let alice = w.member("1", Some("alice"), "Alice");
    w.member("2", Some("bobby"), "Bob");
    let group = w.group("-100001");
    w.group_repository.update_currency(&group, "EUR").unwrap();

    command(&w).handle(&context(&alice, "1", &group, "@bobby 20")).unwrap();

    assert_eq!(w.settlement_repository.list_active(&group).unwrap()[0].currency, "EUR");
    assert_eq!(
        w.api.sent_messages(),
        vec![sent("Settlement recorded:\n\nYou paid 20.00 EUR.")]
    );
}

#[test]
fn replies_when_the_mentioned_person_isnt_recognized() {
    let w = World::new();
    let alice = w.member("1", Some("alice"), "Alice");
    let group = w.group("-100001");

    command(&w)
        .handle(&context(&alice, "1", &group, "@stranger 20"))
        .unwrap();

    assert!(w.settlement_repository.list_active(&group).unwrap().is_empty());
    assert_eq!(
        w.api.sent_messages(),
        vec![sent(
            "I don't recognize <code>@stranger</code> yet — ask them to run /start with me first."
        )]
    );
}

#[test]
fn shows_the_usage_when_no_one_is_mentioned() {
    let w = World::new();
    let alice = w.member("1", Some("alice"), "Alice");
    let group = w.group("-100001");

    command(&w).handle(&context(&alice, "1", &group, "")).unwrap();

    assert_eq!(
        w.api.sent_messages(),
        vec![sent("Usage: /settle <code>@person</code> <code>amount</code>")]
    );
}

#[test]
fn rejects_a_non_positive_amount_quoting_it_as_typed() {
    let w = World::new();
    let alice = w.member("1", Some("alice"), "Alice");
    w.member("2", Some("bobby"), "Bob");
    let group = w.group("-100001");

    command(&w).handle(&context(&alice, "1", &group, "@bobby -5")).unwrap();
    command(&w)
        .handle(&context(&alice, "1", &group, "@bobby 0.00"))
        .unwrap();

    assert_eq!(
        w.api.sent_messages(),
        vec![
            sent("Settlement amount must be positive, was -5"),
            sent("Settlement amount must be positive, was 0.00")
        ]
    );
    assert!(w.settlement_repository.list_active(&group).unwrap().is_empty());
}

#[test]
fn rejects_settling_with_yourself() {
    let w = World::new();
    let alice = w.member("1", Some("alice"), "Alice");
    let group = w.group("-100001");

    command(&w)
        .handle(&context(&alice, "1", &group, "@alice 12.345"))
        .unwrap();

    assert_eq!(w.api.sent_messages(), vec![sent("Cannot settle with yourself")]);
}

#[test]
fn reports_an_amount_that_isnt_a_number() {
    let w = World::new();
    let alice = w.member("1", Some("alice"), "Alice");
    w.member("2", Some("bobby"), "Bob");
    let group = w.group("-100001");

    command(&w)
        .handle(&context(&alice, "1", &group, "@bobby lots"))
        .unwrap();
    command(&w).handle(&context(&alice, "1", &group, "@bobby 5e")).unwrap();

    assert_eq!(
        w.api.sent_messages(),
        vec![
            sent("Character l is neither a decimal digit number, decimal point, nor \"e\" notation exponential mark."),
            sent("Invalid /settle usage"),
        ]
    );
}

#[test]
fn fails_without_recording_an_amount_with_more_than_two_decimals() {
    let w = World::new();
    let alice = w.member("1", Some("alice"), "Alice");
    w.member("2", Some("bobby"), "Bob");
    let group = w.group("-100001");

    assert!(
        command(&w)
            .handle(&context(&alice, "1", &group, "@bobby 12.345"))
            .is_err()
    );

    assert!(w.settlement_repository.list_active(&group).unwrap().is_empty());
    assert!(w.api.sent_messages().is_empty());
}

#[test]
fn records_an_amount_at_the_cap() {
    let w = World::new();
    let alice = w.member("1", Some("alice"), "Alice");
    w.member("2", Some("bobby"), "Bob");
    let group = w.group("-100001");

    command(&w)
        .handle(&context(&alice, "1", &group, "@bobby 1000000000.00"))
        .unwrap();

    assert_eq!(
        w.settlement_repository.list_active(&group).unwrap()[0].amount,
        100_000_000_000
    );
}

#[test]
fn refuses_an_amount_above_the_cap() {
    let w = World::new();
    let alice = w.member("1", Some("alice"), "Alice");
    w.member("2", Some("bobby"), "Bob");
    let group = w.group("-100001");

    command(&w)
        .handle(&context(&alice, "1", &group, "@bobby 1000000000.01"))
        .unwrap();

    assert!(w.settlement_repository.list_active(&group).unwrap().is_empty());
    assert_eq!(
        w.api.sent_messages(),
        vec![sent("Amounts can be at most 1000000000.00.")]
    );
}
