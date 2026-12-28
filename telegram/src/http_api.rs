use std::time::Duration;

use serde::Serialize;
use ureq::Agent;

use crate::api::{
    AnswerCallbackQueryRequest, ApiResult, BotCommand, DeleteMessageRequest, EditMessageTextRequest,
    EditRichMessageRequest, ForceReply, GetChatAdministratorsResponse, GetUpdatesResponse, InlineKeyboardMarkup,
    InputRichMessage, MessageResponse, Refusal, ResponseStatus, SendForceReplyRequest, SendMessageRequest,
    SendRichMessageRequest, SetMyCommandsRequest, TelegramApi, TgChatMember, TgUpdate,
};

pub const DEFAULT_TELEGRAM_API_BASE_URL: &str = "https://api.telegram.org";

const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

pub struct HttpTelegramApi {
    agent: Agent,
    base_url: String,
    bot_token: String,
}

impl HttpTelegramApi {
    // Like the Kotlin client, an error status is not a failure: only replies it reads must parse.
    pub fn new(bot_token: &str, base_url: &str) -> Self {
        let agent: Agent = Agent::config_builder()
            .timeout_global(Some(REQUEST_TIMEOUT))
            .http_status_as_error(false)
            .build()
            .into();
        Self {
            agent,
            base_url: base_url.to_string(),
            bot_token: bot_token.to_string(),
        }
    }

    fn url(&self, method: &str) -> String {
        format!("{}/bot{}/{method}", self.base_url, self.bot_token)
    }

    fn post(&self, method: &str, request: &impl Serialize) -> ApiResult<String> {
        let mut response = self
            .agent
            .post(self.url(method))
            .header("Content-Type", "application/json")
            .send(serde_json::to_string(request)?)?;
        Ok(response.body_mut().read_to_string()?)
    }

    fn sent_message_id(&self, method: &str, request: &impl Serialize) -> ApiResult<i64> {
        let reply = self.post(method, request)?;
        let status: ResponseStatus = serde_json::from_str(&reply)?;
        if !status.ok {
            return Err(Refusal {
                code: status.error_code,
                reason: status.description,
            }
            .into());
        }
        Ok(serde_json::from_str::<MessageResponse>(&reply)?.result.message_id)
    }
}

impl TelegramApi for HttpTelegramApi {
    fn get_updates(&self, offset: Option<i64>, timeout_seconds: u32) -> ApiResult<Vec<TgUpdate>> {
        let mut query = format!("timeout={timeout_seconds}");
        if let Some(offset) = offset {
            query.push_str(&format!("&offset={offset}"));
        }
        // Telegram holds a long poll open for up to timeout_seconds, so the client must wait longer.
        let timeout = Duration::from_secs(u64::from(timeout_seconds) + 10);
        let mut response = self
            .agent
            .get(format!("{}?{query}", self.url("getUpdates")))
            .config()
            .timeout_global(Some(timeout))
            .build()
            .call()?;
        let response: GetUpdatesResponse = serde_json::from_str(&response.body_mut().read_to_string()?)?;
        Ok(response.result)
    }

    fn send_message(&self, chat_id: i64, text: &str, keyboard: Option<&InlineKeyboardMarkup>) -> ApiResult<i64> {
        self.sent_message_id(
            "sendMessage",
            &SendMessageRequest {
                chat_id,
                text,
                parse_mode: "HTML",
                reply_markup: keyboard,
            },
        )
    }

    fn send_force_reply_prompt(&self, chat_id: i64, text: &str) -> ApiResult<i64> {
        self.sent_message_id(
            "sendMessage",
            &SendForceReplyRequest {
                chat_id,
                text,
                parse_mode: "HTML",
                reply_markup: ForceReply { force_reply: true },
            },
        )
    }

    fn send_rich_message(
        &self,
        chat_id: i64,
        rich_message: &InputRichMessage,
        keyboard: Option<&InlineKeyboardMarkup>,
    ) -> ApiResult<i64> {
        self.sent_message_id(
            "sendRichMessage",
            &SendRichMessageRequest {
                chat_id,
                rich_message,
                reply_markup: keyboard,
            },
        )
    }

    fn edit_message_text(
        &self,
        chat_id: i64,
        message_id: i64,
        text: &str,
        keyboard: Option<&InlineKeyboardMarkup>,
    ) -> ApiResult<()> {
        self.post(
            "editMessageText",
            &EditMessageTextRequest {
                chat_id,
                message_id,
                text,
                parse_mode: "HTML",
                reply_markup: keyboard,
            },
        )?;
        Ok(())
    }

    // Rich messages are edited through editMessageText too.
    fn edit_rich_message(
        &self,
        chat_id: i64,
        message_id: i64,
        rich_message: &InputRichMessage,
        keyboard: Option<&InlineKeyboardMarkup>,
    ) -> ApiResult<()> {
        self.post(
            "editMessageText",
            &EditRichMessageRequest {
                chat_id,
                message_id,
                rich_message,
                reply_markup: keyboard,
            },
        )?;
        Ok(())
    }

    fn delete_message(&self, chat_id: i64, message_id: i64) -> ApiResult<()> {
        self.post("deleteMessage", &DeleteMessageRequest { chat_id, message_id })?;
        Ok(())
    }

    fn answer_callback_query(&self, callback_query_id: &str, text: Option<&str>, show_alert: bool) -> ApiResult<()> {
        self.post(
            "answerCallbackQuery",
            &AnswerCallbackQueryRequest {
                callback_query_id,
                text,
                show_alert: show_alert.then_some(true),
            },
        )?;
        Ok(())
    }

    fn get_chat_administrators(&self, chat_id: i64) -> ApiResult<Vec<TgChatMember>> {
        let mut response = self
            .agent
            .get(format!("{}?chat_id={chat_id}", self.url("getChatAdministrators")))
            .call()?;
        let response: GetChatAdministratorsResponse = serde_json::from_str(&response.body_mut().read_to_string()?)?;
        Ok(response.result)
    }

    fn set_my_commands(&self, commands: &[BotCommand]) -> ApiResult<()> {
        self.post("setMyCommands", &SetMyCommandsRequest { commands })?;
        Ok(())
    }
}
