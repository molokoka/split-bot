use std::collections::HashMap;
use std::rc::Rc;

use split_core::{GroupId, MemberId};

use crate::BotResult;
use crate::api::{TgCallbackQuery, TgChatMemberUpdated, TgMessage, TgUpdate, TgUser};
use crate::identity::IdentityResolving;
use crate::learn::owner::OwnerRoutes;
use crate::parsing::parse_command;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommandContext {
    pub chat_id: i64,
    pub member_id: MemberId,
    pub external_user_id: String,
    pub group_id: GroupId,
    pub args: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DmCommandContext {
    pub chat_id: i64,
    pub member_id: MemberId,
    pub external_user_id: String,
    pub args: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GroupJoinContext {
    pub chat_id: i64,
    pub group_id: GroupId,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CallbackContext {
    pub chat_id: i64,
    pub member_id: MemberId,
    pub group_id: GroupId,
    pub callback_query_id: String,
    pub message_id: i64,
    pub data: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReplyContext {
    pub chat_id: i64,
    pub member_id: MemberId,
    pub group_id: GroupId,
    pub reply_to_message_id: i64,
    pub text: String,
}

pub type CommandHandler = Box<dyn Fn(&CommandContext) -> BotResult<()>>;
pub type DmCommandHandler = Box<dyn Fn(&DmCommandContext) -> BotResult<()>>;
pub type GroupJoinHandler = Box<dyn Fn(&GroupJoinContext) -> BotResult<()>>;
pub type CallbackHandler = Box<dyn Fn(&CallbackContext) -> BotResult<()>>;
pub type ReplyHandler = Box<dyn Fn(&ReplyContext) -> BotResult<()>>;

#[derive(Default)]
pub struct CallbackRouting {
    pub flow_handler: Option<CallbackHandler>,
    pub static_handlers: HashMap<String, CallbackHandler>,
}

#[derive(Default)]
pub struct DmRouting {
    pub handlers: HashMap<String, DmCommandHandler>,
    pub fallback_handler: Option<DmCommandHandler>,
}

pub struct ReplyRouting {
    pub handler: Option<ReplyHandler>,
    pub is_tracked: Box<dyn Fn(i64, i64) -> BotResult<bool>>,
}

impl Default for ReplyRouting {
    fn default() -> Self {
        Self {
            handler: None,
            is_tracked: Box::new(|_, _| Ok(false)),
        }
    }
}

pub struct CommandRouter {
    identity: Rc<dyn IdentityResolving>,
    handlers: HashMap<String, CommandHandler>,
    callbacks: CallbackRouting,
    reply: ReplyRouting,
    dm: DmRouting,
    group_join_handler: Option<GroupJoinHandler>,
    owner_routes: Option<OwnerRoutes>,
}

impl CommandRouter {
    pub fn new(identity: Rc<dyn IdentityResolving>, handlers: HashMap<String, CommandHandler>) -> Self {
        Self {
            identity,
            handlers,
            callbacks: CallbackRouting::default(),
            reply: ReplyRouting::default(),
            dm: DmRouting::default(),
            group_join_handler: None,
            owner_routes: None,
        }
    }

    pub fn with_callbacks(self, callbacks: CallbackRouting) -> Self {
        Self { callbacks, ..self }
    }

    pub fn with_reply(self, reply: ReplyRouting) -> Self {
        Self { reply, ..self }
    }

    pub fn with_dm(self, dm: DmRouting) -> Self {
        Self { dm, ..self }
    }

    pub fn with_group_join_handler(self, handler: GroupJoinHandler) -> Self {
        Self {
            group_join_handler: Some(handler),
            ..self
        }
    }

    pub fn with_owner_routes(self, routes: OwnerRoutes) -> Self {
        Self {
            owner_routes: Some(routes),
            ..self
        }
    }

    pub fn handle_update(&self, update: &TgUpdate) -> BotResult<()> {
        if let Some(owner_routes) = &self.owner_routes
            && owner_routes.handle(update)?
        {
            return Ok(());
        }
        if let Some(my_chat_member) = &update.my_chat_member {
            return self.handle_my_chat_member(my_chat_member);
        }
        if let Some(callback_query) = &update.callback_query {
            return self.handle_callback_query(callback_query);
        }
        let Some(message) = &update.message else { return Ok(()) };
        let Some(from) = &message.from else { return Ok(()) };
        let Some(text) = &message.text else { return Ok(()) };

        if text.starts_with('/') {
            return self.handle_command(message, from, text);
        }
        if message.chat.chat_type == "private" {
            return self.handle_private_fallback(message, from);
        }
        self.handle_reply(message, from, text)
    }

    fn resolve_member(&self, from: &TgUser) -> BotResult<MemberId> {
        self.identity
            .resolve_member(&from.id.to_string(), from.username.as_deref(), &from.first_name)
    }

    fn resolve_group_member(&self, chat_id: i64, member_id: &MemberId) -> BotResult<GroupId> {
        let group_id = self.identity.resolve_group(&chat_id.to_string())?;
        self.identity.ensure_group_membership(&group_id, member_id)?;
        Ok(group_id)
    }

    fn handle_my_chat_member(&self, update: &TgChatMemberUpdated) -> BotResult<()> {
        let Some(handler) = &self.group_join_handler else {
            return Ok(());
        };
        let bot_was_just_added_to_a_group = GROUP_CHAT_TYPES.contains(&update.chat.chat_type.as_str())
            && ABSENT_STATUSES.contains(&update.old_chat_member.status.as_str())
            && PRESENT_STATUSES.contains(&update.new_chat_member.status.as_str());
        if !bot_was_just_added_to_a_group {
            return Ok(());
        }
        let group_id = self.identity.resolve_group(&update.chat.id.to_string())?;
        handler(&GroupJoinContext {
            chat_id: update.chat.id,
            group_id,
        })
    }

    fn handle_callback_query(&self, callback_query: &TgCallbackQuery) -> BotResult<()> {
        let Some(message) = &callback_query.message else {
            return Ok(());
        };
        let Some(data) = &callback_query.data else {
            return Ok(());
        };
        let Some(handler) = self
            .callbacks
            .static_handlers
            .get(data)
            .or(self.callbacks.flow_handler.as_ref())
        else {
            return Ok(());
        };
        let member_id = self.resolve_member(&callback_query.from)?;
        let group_id = self.resolve_group_member(message.chat.id, &member_id)?;
        println!("callback \"{data}\" chat={} member={member_id:?}", message.chat.id);
        handler(&CallbackContext {
            chat_id: message.chat.id,
            member_id,
            group_id,
            callback_query_id: callback_query.id.clone(),
            message_id: message.message_id,
            data: data.clone(),
        })
    }

    fn handle_command(&self, message: &TgMessage, from: &TgUser, text: &str) -> BotResult<()> {
        if message.chat.chat_type == "private" {
            return self.handle_private_command(message, from, text);
        }
        let (command, args) = parse_command(text);
        let Some(handler) = self.handlers.get(&command) else {
            println!("unknown command \"/{command}\" chat={}", message.chat.id);
            return Ok(());
        };
        let member_id = self.resolve_member(from)?;
        let group_id = self.resolve_group_member(message.chat.id, &member_id)?;
        println!(
            "command \"/{command}\" chat={} member={member_id:?} args=\"{args}\"",
            message.chat.id
        );
        handler(&CommandContext {
            chat_id: message.chat.id,
            member_id,
            external_user_id: from.id.to_string(),
            group_id,
            args,
        })
    }

    fn handle_private_command(&self, message: &TgMessage, from: &TgUser, text: &str) -> BotResult<()> {
        let (command, args) = parse_command(text);
        let Some(handler) = self.dm.handlers.get(&command).or(self.dm.fallback_handler.as_ref()) else {
            return Ok(());
        };
        let member_id = self.resolve_member(from)?;
        handler(&DmCommandContext {
            chat_id: message.chat.id,
            member_id,
            external_user_id: from.id.to_string(),
            args,
        })
    }

    fn handle_private_fallback(&self, message: &TgMessage, from: &TgUser) -> BotResult<()> {
        let Some(handler) = &self.dm.fallback_handler else {
            return Ok(());
        };
        let member_id = self.resolve_member(from)?;
        handler(&DmCommandContext {
            chat_id: message.chat.id,
            member_id,
            external_user_id: from.id.to_string(),
            args: String::new(),
        })
    }

    fn handle_reply(&self, message: &TgMessage, from: &TgUser, text: &str) -> BotResult<()> {
        let Some(handler) = &self.reply.handler else {
            return Ok(());
        };
        let Some(reply_to_id) = message.reply_to_message.as_ref().map(|it| it.message_id) else {
            println!("ignoring non-reply text chat={}", message.chat.id);
            return Ok(());
        };
        if !(self.reply.is_tracked)(message.chat.id, reply_to_id)? {
            println!(
                "ignoring reply to untracked message {reply_to_id} chat={}",
                message.chat.id
            );
            return Ok(());
        }
        let member_id = self.resolve_member(from)?;
        let group_id = self.resolve_group_member(message.chat.id, &member_id)?;
        println!("reply to {reply_to_id} chat={} member={member_id:?}", message.chat.id);
        handler(&ReplyContext {
            chat_id: message.chat.id,
            member_id,
            group_id,
            reply_to_message_id: reply_to_id,
            text: text.to_string(),
        })
    }
}

const ABSENT_STATUSES: [&str; 2] = ["left", "kicked"];
const PRESENT_STATUSES: [&str; 2] = ["member", "administrator"];
const GROUP_CHAT_TYPES: [&str; 2] = ["group", "supergroup"];
