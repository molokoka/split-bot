use std::rc::Rc;

use super::Learn;
use super::owner::OwnerTap;
use crate::BotResult;
use crate::api::{ApiError, ApiResult, InlineKeyboardButton, InlineKeyboardMarkup, InputRichMessage, TelegramApi};

pub struct OwnerMessage {
    pub about: String,
    pub html: String,
    pub buttons: Vec<InlineKeyboardButton>,
}

impl OwnerMessage {
    fn keyboard(&self) -> Option<InlineKeyboardMarkup> {
        (!self.buttons.is_empty()).then(|| InlineKeyboardMarkup {
            inline_keyboard: vec![self.buttons.clone()],
        })
    }
}

#[derive(Clone)]
pub struct OwnerChat {
    telegram_api: Rc<dyn TelegramApi>,
    owner_id: i64,
}

impl OwnerChat {
    pub fn new(learn: &Learn) -> Self {
        Self {
            telegram_api: learn.telegram_api.clone(),
            owner_id: learn.owner_id,
        }
    }

    pub fn say(&self, text: &str) -> BotResult<()> {
        self.telegram_api.send_message(self.owner_id, text, None)?;
        Ok(())
    }

    pub fn send(&self, message: &OwnerMessage) -> ApiResult<()> {
        let html = InputRichMessage::html(&message.html);
        self.telegram_api
            .send_rich_message(self.owner_id, &html, message.keyboard().as_ref())?;
        Ok(())
    }

    pub fn send_each<T>(
        &self,
        items: &[T],
        draw: impl Fn(&T) -> OwnerMessage,
        on_sent: impl Fn(&T) -> BotResult<()>,
    ) -> BotResult<()> {
        for item in items {
            let message = draw(item);
            match self.send(&message) {
                Ok(()) => on_sent(item)?,
                Err(ApiError::Refused(refusal)) if refusal.is_about_the_message() => {
                    eprintln!("Telegram rejected {}: {refusal}", message.about);
                }
                Err(error) => {
                    eprintln!("Error sending {}, sending no more: {error}", message.about);
                    return Err(error.into());
                }
            }
        }
        Ok(())
    }

    pub fn redraw(&self, tap: &OwnerTap, message: &OwnerMessage) {
        let html = InputRichMessage::html(&message.html);
        if let Err(error) =
            self.telegram_api
                .edit_rich_message(self.owner_id, tap.message_id, &html, message.keyboard().as_ref())
        {
            eprintln!("Error redrawing {}: {error}", message.about);
        }
    }

    pub fn answer(&self, tap: &OwnerTap) -> BotResult<()> {
        self.telegram_api
            .answer_callback_query(&tap.callback_query_id, None, false)?;
        Ok(())
    }

    pub fn alert(&self, tap: &OwnerTap, text: &str) -> BotResult<()> {
        self.telegram_api
            .answer_callback_query(&tap.callback_query_id, Some(text), true)?;
        Ok(())
    }
}
