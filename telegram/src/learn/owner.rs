use std::collections::HashMap;
use std::rc::Rc;

use super::Learn;
use crate::api::{TelegramApi, TgCallbackQuery, TgChat, TgMessage, TgUpdate, TgUser};
use crate::parsing::parse_command;
use crate::text::kt_is_blank;
use crate::{BotError, BotResult};

const OWNER_ID_VARIABLE: &str = "TELEGRAM_OWNER_ID";
const CALLBACK_NAMESPACE: &str = "learn:";
const UNHANDLED_BUTTON: &str = "This message is no longer available.";

pub fn callback_data(prefix: &str, rest: &str) -> String {
    format!("{CALLBACK_NAMESPACE}{prefix}:{rest}")
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnerCommand {
    pub chat_id: i64,
    pub args: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnerTap {
    pub chat_id: i64,
    pub message_id: i64,
    pub callback_query_id: String,
    pub data: String,
}

pub type OwnerCommandHandler = Box<dyn Fn(&OwnerCommand) -> BotResult<()>>;
pub type OwnerTapHandler = Box<dyn Fn(&OwnerTap) -> BotResult<()>>;

pub fn owner_id(getenv: impl Fn(&str) -> Option<String>) -> BotResult<Option<i64>> {
    let Some(value) = getenv(OWNER_ID_VARIABLE).filter(|it| !kt_is_blank(it)) else {
        return Ok(None);
    };
    value
        .parse()
        .ok()
        .filter(|id| value.bytes().all(|it| it.is_ascii_digit()) && *id > 0)
        .map(Some)
        .ok_or_else(|| {
            BotError::Invalid(format!(
                "{OWNER_ID_VARIABLE} must be a positive whole number, not {value:?}"
            ))
        })
}

pub struct OwnerRoutes {
    owner_id: i64,
    telegram_api: Rc<dyn TelegramApi>,
    commands: HashMap<String, OwnerCommandHandler>,
    callbacks: HashMap<String, OwnerTapHandler>,
}

impl OwnerRoutes {
    pub fn new(learn: &Learn) -> Self {
        Self {
            owner_id: learn.owner_id,
            telegram_api: learn.telegram_api.clone(),
            commands: HashMap::new(),
            callbacks: HashMap::new(),
        }
    }

    pub fn on_command(mut self, name: &str, handler: OwnerCommandHandler) -> Self {
        self.commands.insert(name.to_string(), handler);
        self
    }

    pub fn on_callback(mut self, prefix: &str, handler: OwnerTapHandler) -> Self {
        self.callbacks.insert(prefix.to_string(), handler);
        self
    }

    pub fn handle(&self, update: &TgUpdate) -> BotResult<bool> {
        if let Some(callback_query) = &update.callback_query {
            return self.handle_tap(callback_query);
        }
        match &update.message {
            Some(message) => self.handle_message(message),
            None => Ok(false),
        }
    }

    fn is_owners_private_chat(&self, from: &TgUser, chat: &TgChat) -> bool {
        from.id == self.owner_id && chat.id == self.owner_id && chat.chat_type == "private"
    }

    fn handle_message(&self, message: &TgMessage) -> BotResult<bool> {
        let (Some(from), Some(text)) = (&message.from, &message.text) else {
            return Ok(false);
        };
        if !self.is_owners_private_chat(from, &message.chat) || !text.starts_with('/') {
            return Ok(false);
        }
        let (command, args) = parse_command(text);
        let Some(handler) = self.commands.get(&command) else {
            return Ok(false);
        };
        println!("owner command \"/{command}\" args=\"{args}\"");
        handler(&OwnerCommand {
            chat_id: message.chat.id,
            args,
        })?;
        Ok(true)
    }

    fn handle_tap(&self, callback_query: &TgCallbackQuery) -> BotResult<bool> {
        let (Some(message), Some(data)) = (&callback_query.message, &callback_query.data) else {
            return Ok(false);
        };
        if !self.is_owners_private_chat(&callback_query.from, &message.chat) {
            return Ok(false);
        }
        let Some(route) = data.strip_prefix(CALLBACK_NAMESPACE) else {
            return Ok(false);
        };
        println!("owner callback \"{data}\"");
        let (prefix, rest) = route.split_once(':').unwrap_or((route, ""));
        match self.callbacks.get(prefix) {
            Some(handler) => handler(&OwnerTap {
                chat_id: message.chat.id,
                message_id: message.message_id,
                callback_query_id: callback_query.id.clone(),
                data: rest.to_string(),
            })?,
            None => self
                .telegram_api
                .answer_callback_query(&callback_query.id, Some(UNHANDLED_BUTTON), true)?,
        }
        Ok(true)
    }
}
