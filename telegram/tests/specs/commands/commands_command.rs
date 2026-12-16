use std::rc::Rc;

use split_core::{GroupId, MemberId};
use split_telegram::api::{InlineKeyboardButton, InlineKeyboardMarkup};
use split_telegram::commands::{
    BalanceCommand, COMMANDS_ADVANCED_CALLBACK_DATA, COMMANDS_BALANCE_CALLBACK_DATA, COMMANDS_CALLBACK_DATA,
    COMMANDS_SETTLE_CALLBACK_DATA, COMMANDS_SPLIT_CALLBACK_DATA, COMMANDS_TEXT_ADVANCED, COMMANDS_TEXT_BASIC,
    CommandsCommand, SettleCommand,
};
use split_telegram::router::CallbackContext;
use split_telegram::splitflow::{SplitDraftField, split_draft_prompt_text};

use super::{context, sent};
use crate::support::World;

fn commands_keyboard() -> Option<InlineKeyboardMarkup> {
    Some(InlineKeyboardMarkup {
        inline_keyboard: vec![
            vec![
                InlineKeyboardButton::callback("🧾 Split", COMMANDS_SPLIT_CALLBACK_DATA),
                InlineKeyboardButton::callback("💰 Balance", COMMANDS_BALANCE_CALLBACK_DATA),
                InlineKeyboardButton::callback("🤝 Settle", COMMANDS_SETTLE_CALLBACK_DATA),
            ],
            vec![InlineKeyboardButton::callback(
                "⚙️ Advanced",
                COMMANDS_ADVANCED_CALLBACK_DATA,
            )],
        ],
    })
}

fn command(w: &World) -> CommandsCommand {
    let balance = BalanceCommand::new(
        w.group_repository.clone(),
        w.member_repository.clone(),
        w.expense_repository.clone(),
        w.settlement_repository.clone(),
        w.platform_directory.clone(),
        w.api.clone(),
    );
    let settle = SettleCommand::new(
        w.platform_directory.clone(),
        w.group_repository.clone(),
        w.settlement_repository.clone(),
        w.api.clone(),
    );
    CommandsCommand::new(
        w.api.clone(),
        Rc::new(balance),
        Rc::new(settle),
        w.split_command.clone(),
    )
}

fn alice_only(w: &World) -> (MemberId, GroupId) {
    let alice = w.member("1", Some("alice"), "Alice");
    let group = w.group("-100001");
    w.joined(&group, std::slice::from_ref(&alice));
    (alice, group)
}

fn tap(member_id: &MemberId, group_id: &GroupId, data: &str) -> CallbackContext {
    CallbackContext {
        chat_id: -100,
        member_id: member_id.clone(),
        group_id: group_id.clone(),
        callback_query_id: "cbq1".into(),
        message_id: 42,
        data: data.into(),
    }
}

fn answered_plainly() -> Vec<(String, Option<String>, bool)> {
    vec![("cbq1".to_string(), None, false)]
}

#[test]
fn commands_command_sends_the_basic_commands_text_with_split_balance_settle_and_advanced_buttons() {
    let w = World::new();
    let (alice, group) = alice_only(&w);

    command(&w).handle(&context(&alice, "1", &group, "")).unwrap();

    assert_eq!(w.api.sent_messages(), vec![sent(COMMANDS_TEXT_BASIC)]);
    assert_eq!(w.api.sent_keyboards(), vec![commands_keyboard()]);
}

#[test]
fn handle_welcome_callback_sends_the_basic_commands_text_and_answers_the_callback_query() {
    let w = World::new();
    let (alice, group) = alice_only(&w);

    command(&w)
        .handle_welcome_callback(&tap(&alice, &group, COMMANDS_CALLBACK_DATA))
        .unwrap();

    assert_eq!(w.api.sent_messages(), vec![sent(COMMANDS_TEXT_BASIC)]);
    assert_eq!(w.api.sent_keyboards(), vec![commands_keyboard()]);
    assert_eq!(w.api.answered_callbacks(), answered_plainly());
}

#[test]
fn handle_advanced_callback_sends_the_advanced_commands_text_and_answers_the_callback_query() {
    let w = World::new();
    let (alice, group) = alice_only(&w);

    command(&w)
        .handle_advanced_callback(&tap(&alice, &group, COMMANDS_ADVANCED_CALLBACK_DATA))
        .unwrap();

    assert_eq!(w.api.sent_messages(), vec![sent(COMMANDS_TEXT_ADVANCED)]);
    assert_eq!(w.api.sent_keyboards(), vec![None]);
    assert_eq!(w.api.answered_callbacks(), answered_plainly());
}

#[test]
fn handle_split_callback_starts_the_guided_split_draft_and_answers_the_callback_query() {
    let w = World::new();
    let (alice, group) = alice_only(&w);
    w.set_group_id(group.clone());

    command(&w)
        .handle_split_callback(&tap(&alice, &group, COMMANDS_SPLIT_CALLBACK_DATA))
        .unwrap();

    assert_eq!(
        w.current_draft().map(|it| it.awaiting),
        Some(SplitDraftField::Description)
    );
    assert_eq!(
        w.api.sent_force_reply_prompts(),
        vec![(-100, split_draft_prompt_text(SplitDraftField::Description, "USD", &[]))]
    );
    assert_eq!(w.api.answered_callbacks(), answered_plainly());
}

#[test]
fn handle_balance_callback_shows_the_tappers_balance_and_answers_the_callback_query() {
    let w = World::new();
    let (alice, group) = alice_only(&w);

    command(&w)
        .handle_balance_callback(&tap(&alice, &group, COMMANDS_BALANCE_CALLBACK_DATA))
        .unwrap();

    assert_eq!(w.api.sent_messages(), vec![sent("You're all settled up!")]);
    assert_eq!(w.api.answered_callbacks(), answered_plainly());
}

#[test]
fn handle_settle_callback_shows_the_settle_usage_hint_and_answers_the_callback_query() {
    let w = World::new();
    let (alice, group) = alice_only(&w);

    command(&w)
        .handle_settle_callback(&tap(&alice, &group, COMMANDS_SETTLE_CALLBACK_DATA))
        .unwrap();

    assert_eq!(
        w.api.sent_messages(),
        vec![sent("Usage: /settle <code>@person</code> <code>amount</code>")]
    );
    assert_eq!(w.api.answered_callbacks(), answered_plainly());
}
