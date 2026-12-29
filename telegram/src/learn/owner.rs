use std::collections::HashMap;

use super::Learn;
use super::chat::OwnerChat;
use crate::BotResult;
use crate::api::{TgCallbackQuery, TgChat, TgMessage, TgUpdate, TgUser};
use crate::parsing::parse_command;

const CALLBACK_NAMESPACE: &str = "learn:";
const UNHANDLED_BUTTON: &str = "This message is no longer available.";

pub fn callback_data(prefix: &str, rest: &str) -> String {
    format!("{CALLBACK_NAMESPACE}{prefix}:{rest}")
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnerTap {
    pub message_id: i64,
    pub callback_query_id: String,
    pub data: String,
}

pub type OwnerCommandHandler = Box<dyn Fn(&str) -> BotResult<()>>;
pub type OwnerTapHandler = Box<dyn Fn(&OwnerTap) -> BotResult<()>>;

pub struct OwnerRoutes {
    owner_id: i64,
    chat: OwnerChat,
    commands: HashMap<String, OwnerCommandHandler>,
    callbacks: HashMap<String, OwnerTapHandler>,
}

impl OwnerRoutes {
    pub fn new(learn: &Learn) -> Self {
        Self {
            owner_id: learn.owner_id,
            chat: OwnerChat::new(learn),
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
        handler(&args)?;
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
        let tap = OwnerTap {
            message_id: message.message_id,
            callback_query_id: callback_query.id.clone(),
            data: rest.to_string(),
        };
        match self.callbacks.get(prefix) {
            Some(handler) => handler(&tap)?,
            None => self.chat.alert(&tap, UNHANDLED_BUTTON)?,
        }
        Ok(true)
    }
}
