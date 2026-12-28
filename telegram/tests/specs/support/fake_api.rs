use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use split_telegram::api::{
    ApiError, ApiResult, BotCommand, InlineKeyboardMarkup, InputRichMessage, Refusal, TelegramApi, TgChatMember,
    TgUpdate,
};

use super::transcript::{ChatEvent, button_label_on};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SendFailure {
    Unreachable,
    AnswerLost,
}

// Records every send/edit/delete in order, so a spec can render the chat rather than sift parallel lists.
pub struct FakeTelegramApi {
    pub events: RefCell<Vec<ChatEvent>>,
    // Who is acting right now, so an alert can name who saw it.
    pub current_actor: RefCell<Option<String>>,
    pub sent_messages: RefCell<Vec<(i64, String)>>,
    pub sent_rich_messages: RefCell<Vec<(i64, InputRichMessage)>>,
    pub sent_keyboards: RefCell<Vec<Option<InlineKeyboardMarkup>>>,
    pub sent_force_reply_prompts: RefCell<Vec<(i64, String)>>,
    pub edited_messages: RefCell<Vec<(i64, i64, String)>>,
    pub edited_rich_messages: RefCell<Vec<(i64, i64, InputRichMessage)>>,
    pub edited_keyboards: RefCell<Vec<Option<InlineKeyboardMarkup>>>,
    pub deleted_messages: RefCell<Vec<(i64, i64)>>,
    pub answered_callbacks: RefCell<Vec<(String, Option<String>, bool)>>,
    pub chat_administrators: RefCell<Vec<TgChatMember>>,
    pub updates_to_return: RefCell<Vec<TgUpdate>>,
    pub get_updates_error: RefCell<Option<String>>,
    pub get_updates_offsets: RefCell<Vec<Option<i64>>>,
    pub get_updates_timeouts: RefCell<Vec<u32>>,
    pub set_my_commands_calls: RefCell<Vec<Vec<BotCommand>>>,
    pub send_failure: Cell<Option<(usize, SendFailure)>>,
    pub refused_concepts: RefCell<HashMap<String, Refusal>>,
    pub rich_send_attempts: Cell<usize>,
    pub refuses_edits: Cell<bool>,
    next_message_id: Cell<i64>,
}

impl Default for FakeTelegramApi {
    fn default() -> Self {
        Self {
            events: RefCell::default(),
            current_actor: RefCell::default(),
            sent_messages: RefCell::default(),
            sent_rich_messages: RefCell::default(),
            sent_keyboards: RefCell::default(),
            sent_force_reply_prompts: RefCell::default(),
            edited_messages: RefCell::default(),
            edited_rich_messages: RefCell::default(),
            edited_keyboards: RefCell::default(),
            deleted_messages: RefCell::default(),
            answered_callbacks: RefCell::default(),
            chat_administrators: RefCell::default(),
            updates_to_return: RefCell::default(),
            get_updates_error: RefCell::default(),
            get_updates_offsets: RefCell::default(),
            get_updates_timeouts: RefCell::default(),
            set_my_commands_calls: RefCell::default(),
            send_failure: Cell::default(),
            refused_concepts: RefCell::default(),
            rich_send_attempts: Cell::default(),
            refuses_edits: Cell::default(),
            next_message_id: Cell::new(1),
        }
    }
}

impl FakeTelegramApi {
    fn next_id(&self) -> i64 {
        let id = self.next_message_id.get();
        self.next_message_id.set(id + 1);
        id
    }

    pub fn fail_rich_send(&self, nth_from_now: usize, failure: SendFailure) {
        self.send_failure.set(Some((nth_from_now, failure)));
    }

    pub fn refuse_concept(&self, term: &str, refusal: Refusal) {
        self.refused_concepts.borrow_mut().insert(term.to_string(), refusal);
    }

    pub fn accept_every_concept(&self) {
        self.refused_concepts.borrow_mut().clear();
    }

    fn refusal_of(&self, rich_message: &InputRichMessage) -> Option<Refusal> {
        let InputRichMessage::Html(html) = rich_message else {
            return None;
        };
        let refused = self.refused_concepts.borrow();
        let term = refused
            .keys()
            .find(|it| html.contains(&format!("<h3>{it}</h3>")) || html.contains(&format!("<b>What is “{it}”?</b>")))?;
        refused.get(term).cloned()
    }

    fn failure_of_this_send(&self) -> Option<SendFailure> {
        match self.send_failure.take()? {
            (1, failure) => Some(failure),
            (nth, failure) => {
                self.fail_rich_send(nth - 1, failure);
                None
            }
        }
    }

    pub fn sent_messages(&self) -> Vec<(i64, String)> {
        self.sent_messages.borrow().clone()
    }

    pub fn sent_texts(&self) -> Vec<String> {
        self.sent_messages
            .borrow()
            .iter()
            .map(|(_, text)| text.clone())
            .collect()
    }

    pub fn sent_rich_messages(&self) -> Vec<(i64, InputRichMessage)> {
        self.sent_rich_messages.borrow().clone()
    }

    pub fn sent_keyboards(&self) -> Vec<Option<InlineKeyboardMarkup>> {
        self.sent_keyboards.borrow().clone()
    }

    pub fn sent_force_reply_prompts(&self) -> Vec<(i64, String)> {
        self.sent_force_reply_prompts.borrow().clone()
    }

    pub fn edited_messages(&self) -> Vec<(i64, i64, String)> {
        self.edited_messages.borrow().clone()
    }

    pub fn edited_rich_messages(&self) -> Vec<(i64, i64, InputRichMessage)> {
        self.edited_rich_messages.borrow().clone()
    }

    pub fn deleted_messages(&self) -> Vec<(i64, i64)> {
        self.deleted_messages.borrow().clone()
    }

    pub fn answered_callbacks(&self) -> Vec<(String, Option<String>, bool)> {
        self.answered_callbacks.borrow().clone()
    }

    // Records that actor sent text into the chat, optionally as a reply.
    pub fn user_said(&self, actor: &str, text: &str, reply_to_message_id: Option<i64>) {
        *self.current_actor.borrow_mut() = Some(actor.to_string());
        self.events.borrow_mut().push(ChatEvent::UserSent {
            actor: actor.to_string(),
            text: text.to_string(),
            reply_to_message_id,
        });
    }

    // Labels the tap from the message's live keyboard, falling back to the raw callback data.
    pub fn user_tapped(&self, actor: &str, message_id: i64, callback_data: &str) {
        *self.current_actor.borrow_mut() = Some(actor.to_string());
        let label = button_label_on(&self.events.borrow(), message_id, callback_data)
            .unwrap_or_else(|| callback_data.to_string());
        self.events.borrow_mut().push(ChatEvent::UserTapped {
            actor: actor.to_string(),
            button_label: label,
            message_id,
        });
    }
}

impl TelegramApi for FakeTelegramApi {
    fn get_updates(&self, offset: Option<i64>, timeout_seconds: u32) -> ApiResult<Vec<TgUpdate>> {
        self.get_updates_offsets.borrow_mut().push(offset);
        self.get_updates_timeouts.borrow_mut().push(timeout_seconds);
        if let Some(message) = self.get_updates_error.borrow().clone() {
            return Err(ApiError::Other(message));
        }
        Ok(self.updates_to_return.borrow().clone())
    }

    fn send_message(&self, chat_id: i64, text: &str, keyboard: Option<&InlineKeyboardMarkup>) -> ApiResult<i64> {
        self.sent_messages.borrow_mut().push((chat_id, text.to_string()));
        self.sent_keyboards.borrow_mut().push(keyboard.cloned());
        let message_id = self.next_id();
        self.events.borrow_mut().push(ChatEvent::BotSent {
            message_id,
            text: Some(text.to_string()),
            rich_message: None,
            keyboard: keyboard.cloned(),
            is_force_reply: false,
        });
        Ok(message_id)
    }

    fn send_force_reply_prompt(&self, chat_id: i64, text: &str) -> ApiResult<i64> {
        self.sent_force_reply_prompts
            .borrow_mut()
            .push((chat_id, text.to_string()));
        let message_id = self.next_id();
        self.events.borrow_mut().push(ChatEvent::BotSent {
            message_id,
            text: Some(text.to_string()),
            rich_message: None,
            keyboard: None,
            is_force_reply: true,
        });
        Ok(message_id)
    }

    fn send_rich_message(
        &self,
        chat_id: i64,
        rich_message: &InputRichMessage,
        keyboard: Option<&InlineKeyboardMarkup>,
    ) -> ApiResult<i64> {
        self.rich_send_attempts.set(self.rich_send_attempts.get() + 1);
        if let Some(refusal) = self.refusal_of(rich_message) {
            return Err(refusal.into());
        }
        let failure = self.failure_of_this_send();
        if failure == Some(SendFailure::Unreachable) {
            return Err(ApiError::Other("simulated unreachable Telegram".into()));
        }
        self.sent_rich_messages
            .borrow_mut()
            .push((chat_id, rich_message.clone()));
        self.sent_keyboards.borrow_mut().push(keyboard.cloned());
        let message_id = self.next_id();
        self.events.borrow_mut().push(ChatEvent::BotSent {
            message_id,
            text: None,
            rich_message: Some(rich_message.clone()),
            keyboard: keyboard.cloned(),
            is_force_reply: false,
        });
        match failure {
            Some(SendFailure::AnswerLost) => Err(ApiError::Other("simulated lost answer".into())),
            _ => Ok(message_id),
        }
    }

    fn edit_message_text(
        &self,
        chat_id: i64,
        message_id: i64,
        text: &str,
        keyboard: Option<&InlineKeyboardMarkup>,
    ) -> ApiResult<()> {
        self.edited_messages
            .borrow_mut()
            .push((chat_id, message_id, text.to_string()));
        self.edited_keyboards.borrow_mut().push(keyboard.cloned());
        self.events.borrow_mut().push(ChatEvent::BotEdited {
            message_id,
            text: Some(text.to_string()),
            rich_message: None,
            keyboard: keyboard.cloned(),
        });
        Ok(())
    }

    fn edit_rich_message(
        &self,
        chat_id: i64,
        message_id: i64,
        rich_message: &InputRichMessage,
        keyboard: Option<&InlineKeyboardMarkup>,
    ) -> ApiResult<()> {
        if self.refuses_edits.get() {
            return Err(ApiError::Other("simulated refused edit".into()));
        }
        self.edited_rich_messages
            .borrow_mut()
            .push((chat_id, message_id, rich_message.clone()));
        self.edited_keyboards.borrow_mut().push(keyboard.cloned());
        self.events.borrow_mut().push(ChatEvent::BotEdited {
            message_id,
            text: None,
            rich_message: Some(rich_message.clone()),
            keyboard: keyboard.cloned(),
        });
        Ok(())
    }

    fn delete_message(&self, chat_id: i64, message_id: i64) -> ApiResult<()> {
        self.deleted_messages.borrow_mut().push((chat_id, message_id));
        self.events.borrow_mut().push(ChatEvent::BotDeleted { message_id });
        Ok(())
    }

    fn answer_callback_query(&self, callback_query_id: &str, text: Option<&str>, show_alert: bool) -> ApiResult<()> {
        self.answered_callbacks.borrow_mut().push((
            callback_query_id.to_string(),
            text.map(str::to_string),
            show_alert,
        ));
        if let Some(text) = text {
            let actor = self.current_actor.borrow().clone();
            self.events.borrow_mut().push(ChatEvent::BotAlerted {
                actor,
                text: text.to_string(),
            });
        }
        Ok(())
    }

    fn get_chat_administrators(&self, _chat_id: i64) -> ApiResult<Vec<TgChatMember>> {
        Ok(self.chat_administrators.borrow().clone())
    }

    fn set_my_commands(&self, commands: &[BotCommand]) -> ApiResult<()> {
        self.set_my_commands_calls.borrow_mut().push(commands.to_vec());
        Ok(())
    }
}
