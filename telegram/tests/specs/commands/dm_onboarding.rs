use std::rc::Rc;

use split_core::MemberId;
use split_telegram::api::{InlineKeyboardButton, InlineKeyboardMarkup};
use split_telegram::commands::{DmFallbackCommand, DmStartCommand};
use split_telegram::router::DmCommandContext;

use crate::support::FakeTelegramApi;

const DM_START_TEXT: &str = "👋 Hi! I split expenses for groups of friends, right inside Telegram.\n\nI only work inside a group chat — I can't track anything here in a DM.\n\nTo get started:\n1. Tap the button below and pick a group\n2. Once I'm in, everyone who wants to be <code>@mentioned</code> in /split should also send me /start — same as you just did here\n3. Then just /split an expense and I'll take it from there";

fn add_to_group_keyboard() -> Option<InlineKeyboardMarkup> {
    Some(InlineKeyboardMarkup {
        inline_keyboard: vec![vec![InlineKeyboardButton::url(
            "➕ Add me to a group",
            "https://t.me/split_bot?startgroup=split",
        )]],
    })
}

fn context() -> DmCommandContext {
    DmCommandContext {
        chat_id: 555,
        member_id: MemberId::new("m1"),
        external_user_id: "1".into(),
        args: String::new(),
    }
}

#[test]
fn dm_start_command_explains_the_bot_only_works_in_groups_and_offers_an_add_to_group_button() {
    let api = Rc::new(FakeTelegramApi::default());

    DmStartCommand::new("split_bot", api.clone())
        .handle(&context())
        .unwrap();

    assert_eq!(api.sent_messages(), vec![(555, DM_START_TEXT.to_string())]);
    assert_eq!(api.sent_keyboards(), vec![add_to_group_keyboard()]);
}

#[test]
fn dm_fallback_command_nudges_the_user_to_add_the_bot_to_a_group_first() {
    let api = Rc::new(FakeTelegramApi::default());

    DmFallbackCommand::new("split_bot", api.clone())
        .handle(&context())
        .unwrap();

    assert_eq!(
        api.sent_messages(),
        vec![(555, "I only work inside group chats — add me to one first.".to_string())]
    );
    assert_eq!(api.sent_keyboards(), vec![add_to_group_keyboard()]);
}
