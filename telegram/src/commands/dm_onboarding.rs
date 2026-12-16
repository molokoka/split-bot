use std::rc::Rc;

use crate::BotResult;
use crate::api::{InlineKeyboardButton, InlineKeyboardMarkup, TelegramApi};
use crate::router::DmCommandContext;

pub const ADD_TO_GROUP_DEEP_LINK_PAYLOAD: &str = "split";

const DM_START_TEXT: &str = "👋 Hi! I split expenses for groups of friends, right inside Telegram.\n\nI only work inside a group chat — I can't track anything here in a DM.\n\nTo get started:\n1. Tap the button below and pick a group\n2. Once I'm in, everyone who wants to be <code>@mentioned</code> in /split should also send me /start — same as you just did here\n3. Then just /split an expense and I'll take it from there";

fn add_to_group_keyboard(bot_username: &str) -> InlineKeyboardMarkup {
    let add_to_group_url = format!("https://t.me/{bot_username}?startgroup={ADD_TO_GROUP_DEEP_LINK_PAYLOAD}");
    InlineKeyboardMarkup {
        inline_keyboard: vec![vec![InlineKeyboardButton::url(
            "➕ Add me to a group",
            add_to_group_url,
        )]],
    }
}

pub struct DmStartCommand {
    bot_username: String,
    telegram_api: Rc<dyn TelegramApi>,
}

impl DmStartCommand {
    pub fn new(bot_username: &str, telegram_api: Rc<dyn TelegramApi>) -> Self {
        Self {
            bot_username: bot_username.to_string(),
            telegram_api,
        }
    }

    pub fn handle(&self, context: &DmCommandContext) -> BotResult<()> {
        self.telegram_api.send_message(
            context.chat_id,
            DM_START_TEXT,
            Some(&add_to_group_keyboard(&self.bot_username)),
        )?;
        Ok(())
    }
}

pub struct DmFallbackCommand {
    bot_username: String,
    telegram_api: Rc<dyn TelegramApi>,
}

impl DmFallbackCommand {
    pub fn new(bot_username: &str, telegram_api: Rc<dyn TelegramApi>) -> Self {
        Self {
            bot_username: bot_username.to_string(),
            telegram_api,
        }
    }

    pub fn handle(&self, context: &DmCommandContext) -> BotResult<()> {
        self.telegram_api.send_message(
            context.chat_id,
            "I only work inside group chats — add me to one first.",
            Some(&add_to_group_keyboard(&self.bot_username)),
        )?;
        Ok(())
    }
}
