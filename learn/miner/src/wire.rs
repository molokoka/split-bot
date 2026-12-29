use serde::Deserialize;
use time::OffsetDateTime;

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Line {
    User(MessageLine),
    Assistant(MessageLine),
    Attachment(AttachmentLine),
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Envelope {
    pub uuid: String,
    pub session_id: String,
    pub cwd: String,
    #[serde(with = "time::serde::rfc3339")]
    pub timestamp: OffsetDateTime,
    #[serde(default)]
    pub is_sidechain: bool,
    #[serde(default)]
    pub is_meta: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MessageLine {
    #[serde(flatten)]
    pub envelope: Envelope,
    pub prompt_source: Option<String>,
    pub message: MessageBody,
}

#[derive(Deserialize)]
pub struct MessageBody {
    pub content: Content,
}

#[derive(Deserialize)]
pub struct AttachmentLine {
    #[serde(flatten)]
    pub envelope: Envelope,
    pub attachment: Attachment,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Attachment {
    #[serde(rename_all = "camelCase")]
    QueuedCommand {
        #[serde(default)]
        human_turn: bool,
        prompt: Content,
    },
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
#[serde(untagged)]
pub enum Content {
    Text(String),
    Blocks(Vec<Block>),
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Block {
    Text {
        text: String,
    },
    #[serde(other)]
    Other,
}

impl Content {
    pub fn into_text(self) -> String {
        match self {
            Content::Text(text) => text,
            Content::Blocks(blocks) => {
                let texts: Vec<String> = blocks
                    .into_iter()
                    .filter_map(|block| match block {
                        Block::Text { text } => Some(text),
                        Block::Other => None,
                    })
                    .collect();
                texts.join("\n\n")
            }
        }
    }
}
