use std::fmt;

use serde::{Deserialize, Serialize};

const BAD_REQUEST: i64 = 400;

#[derive(Debug, thiserror::Error)]
pub enum ApiError {
    #[error("{0}")]
    Other(String),
    #[error(transparent)]
    Http(#[from] ureq::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Refused(#[from] Refusal),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    pub code: Option<i64>,
    pub reason: Option<String>,
}

impl Refusal {
    pub fn is_about_the_message(&self) -> bool {
        self.code == Some(BAD_REQUEST) && !self.is_chat_not_found()
    }

    fn is_chat_not_found(&self) -> bool {
        self.reason
            .as_ref()
            .is_some_and(|it| it.to_lowercase().contains("chat not found"))
    }
}

impl std::error::Error for Refusal {}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.code {
            Some(code) => write!(f, "{code} ")?,
            None => f.write_str("no code ")?,
        }
        f.write_str(self.reason.as_deref().unwrap_or("no reason given"))
    }
}

pub type ApiResult<T> = Result<T, ApiError>;

pub trait TelegramApi {
    fn get_updates(&self, offset: Option<i64>, timeout_seconds: u32) -> ApiResult<Vec<TgUpdate>>;
    fn send_message(&self, chat_id: i64, text: &str, keyboard: Option<&InlineKeyboardMarkup>) -> ApiResult<i64>;
    fn send_force_reply_prompt(&self, chat_id: i64, text: &str) -> ApiResult<i64>;
    fn send_rich_message(
        &self,
        chat_id: i64,
        rich_message: &InputRichMessage,
        keyboard: Option<&InlineKeyboardMarkup>,
    ) -> ApiResult<i64>;
    fn edit_message_text(
        &self,
        chat_id: i64,
        message_id: i64,
        text: &str,
        keyboard: Option<&InlineKeyboardMarkup>,
    ) -> ApiResult<()>;
    fn edit_rich_message(
        &self,
        chat_id: i64,
        message_id: i64,
        rich_message: &InputRichMessage,
        keyboard: Option<&InlineKeyboardMarkup>,
    ) -> ApiResult<()>;
    fn delete_message(&self, chat_id: i64, message_id: i64) -> ApiResult<()>;
    fn answer_callback_query(&self, callback_query_id: &str, text: Option<&str>, show_alert: bool) -> ApiResult<()>;
    fn get_chat_administrators(&self, chat_id: i64) -> ApiResult<Vec<TgChatMember>>;
    fn set_my_commands(&self, commands: &[BotCommand]) -> ApiResult<()>;
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TgUser {
    pub id: i64,
    pub first_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub username: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TgChat {
    pub id: i64,
    #[serde(rename = "type")]
    pub chat_type: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TgMessage {
    pub message_id: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<TgUser>,
    pub chat: TgChat,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reply_to_message: Option<Box<TgMessage>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TgCallbackQuery {
    pub id: String,
    pub from: TgUser,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<TgMessage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TgChatMemberUpdated {
    pub chat: TgChat,
    pub old_chat_member: TgChatMember,
    pub new_chat_member: TgChatMember,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TgUpdate {
    pub update_id: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<TgMessage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub callback_query: Option<TgCallbackQuery>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub my_chat_member: Option<TgChatMemberUpdated>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InlineKeyboardButton {
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub callback_data: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

impl InlineKeyboardButton {
    pub fn callback(text: impl Into<String>, callback_data: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            callback_data: Some(callback_data.into()),
            url: None,
        }
    }

    pub fn url(text: impl Into<String>, url: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            callback_data: None,
            url: Some(url.into()),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InlineKeyboardMarkup {
    pub inline_keyboard: Vec<Vec<InlineKeyboardButton>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForceReply {
    pub force_reply: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TgChatMember {
    pub status: String,
    pub user: TgUser,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GetUpdatesResponse {
    pub ok: bool,
    #[serde(default)]
    pub result: Vec<TgUpdate>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GetChatAdministratorsResponse {
    pub ok: bool,
    #[serde(default)]
    pub result: Vec<TgChatMember>,
}

#[derive(Debug, Serialize)]
pub struct SendMessageRequest<'a> {
    pub chat_id: i64,
    pub text: &'a str,
    pub parse_mode: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reply_markup: Option<&'a InlineKeyboardMarkup>,
}

#[derive(Debug, Serialize)]
pub struct EditMessageTextRequest<'a> {
    pub chat_id: i64,
    pub message_id: i64,
    pub text: &'a str,
    pub parse_mode: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reply_markup: Option<&'a InlineKeyboardMarkup>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeleteMessageRequest {
    pub chat_id: i64,
    pub message_id: i64,
}

#[derive(Debug, Serialize)]
pub struct SendForceReplyRequest<'a> {
    pub chat_id: i64,
    pub text: &'a str,
    pub parse_mode: &'a str,
    pub reply_markup: ForceReply,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BotCommand {
    pub command: String,
    pub description: String,
}

impl BotCommand {
    pub fn new(command: impl Into<String>, description: impl Into<String>) -> Self {
        Self {
            command: command.into(),
            description: description.into(),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct SetMyCommandsRequest<'a> {
    pub commands: &'a [BotCommand],
}

#[derive(Debug, Serialize)]
pub struct AnswerCallbackQueryRequest<'a> {
    pub callback_query_id: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub show_alert: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct ResponseStatus {
    pub ok: bool,
    #[serde(default)]
    pub error_code: Option<i64>,
    #[serde(default)]
    pub description: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MessageResponse {
    pub ok: bool,
    pub result: TgMessage,
}

// Telegram Bot API 10.1+ rich messages: block text is literal, so callers don't HTML-escape it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum RichBlock {
    #[serde(rename = "paragraph")]
    Paragraph { text: String },
    #[serde(rename = "table")]
    Table(RichBlockTable),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RichBlockTable {
    pub cells: Vec<Vec<RichBlockTableCell>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub caption: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RichBlockTableCell {
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_header: Option<bool>,
}

impl RichBlockTableCell {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            is_header: None,
        }
    }

    pub fn header(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            is_header: Some(true),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum InputRichMessage {
    Blocks(Vec<RichBlock>),
    Html(String),
}

impl InputRichMessage {
    pub fn paragraph(text: impl Into<String>) -> Self {
        Self::Blocks(vec![RichBlock::Paragraph { text: text.into() }])
    }

    pub fn table(cells: Vec<Vec<RichBlockTableCell>>, caption: Option<&str>) -> Self {
        Self::Blocks(vec![RichBlock::Table(RichBlockTable {
            cells,
            caption: caption.map(str::to_string),
        })])
    }

    pub fn html(html: impl Into<String>) -> Self {
        Self::Html(html.into())
    }
}

#[derive(Debug, Serialize)]
pub struct SendRichMessageRequest<'a> {
    pub chat_id: i64,
    pub rich_message: &'a InputRichMessage,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reply_markup: Option<&'a InlineKeyboardMarkup>,
}

#[derive(Debug, Serialize)]
pub struct EditRichMessageRequest<'a> {
    pub chat_id: i64,
    pub message_id: i64,
    pub rich_message: &'a InputRichMessage,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reply_markup: Option<&'a InlineKeyboardMarkup>,
}
