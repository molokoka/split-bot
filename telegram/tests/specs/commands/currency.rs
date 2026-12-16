use split_core::{GroupRepository, MemberId};
use split_telegram::commands::CurrencyCommand;

use super::{context, sent};
use crate::support::World;

#[test]
fn sets_the_groups_default_currency() {
    let w = World::new();
    let group = w.group("-100001");

    CurrencyCommand::new(w.group_repository.clone(), w.api.clone())
        .handle(&context(&MemberId::new("m1"), "1", &group, "EUR"))
        .unwrap();

    assert_eq!(
        w.group_repository.find(&group).unwrap().unwrap().default_currency,
        "EUR"
    );
    assert_eq!(
        w.api.sent_messages(),
        vec![sent(
            "Currency updated:\n\nThis group's default currency is now EUR — new expenses use EUR unless you set a different currency inline, e.g. <code>/split 90 USD dinner @bob</code>."
        )]
    );
}

#[test]
fn accepts_a_lowercase_code_with_surrounding_spaces() {
    let w = World::new();
    let group = w.group("-100001");

    CurrencyCommand::new(w.group_repository.clone(), w.api.clone())
        .handle(&context(&MemberId::new("m1"), "1", &group, " gbp "))
        .unwrap();

    assert_eq!(
        w.group_repository.find(&group).unwrap().unwrap().default_currency,
        "GBP"
    );
}

#[test]
fn rejects_an_invalid_currency_code() {
    let w = World::new();
    let group = w.group("-100001");

    CurrencyCommand::new(w.group_repository.clone(), w.api.clone())
        .handle(&context(&MemberId::new("m1"), "1", &group, "not a code"))
        .unwrap();

    assert_eq!(
        w.group_repository.find(&group).unwrap().unwrap().default_currency,
        "USD"
    );
    assert_eq!(
        w.api.sent_messages(),
        vec![sent("Usage: /currency <code>currency</code>, e.g. /currency EUR")]
    );
}
