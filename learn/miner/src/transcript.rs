use std::sync::LazyLock;

use regex::Regex;
use serde::Deserialize;
use time::{OffsetDateTime, UtcOffset};

const TYPED_SOURCES: [&str; 3] = ["typed", "queued", "suggestion_accepted"];
const COMMAND_TAGS: [&str; 3] = ["<command-name>", "<command-message>", "<bash-input>"];
const COMMAND_OUTPUT_TAGS: [&str; 4] = [
    "<local-command-",
    "<bash-stdout>",
    "<bash-stderr>",
    "<task-notification>",
];
const HIDDEN_TAGS: [&str; 2] = ["pasted_content", "system-reminder"];

static SLASH_COMMAND: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^/[A-Za-z][\w:-]*(\s|$)").unwrap());

pub struct Message {
    pub uuid: String,
    pub session_id: String,
    pub project: String,
    pub at: OffsetDateTime,
    pub kind: MessageKind,
}

pub enum MessageKind {
    Typed(String),
    Command,
    Assistant(String),
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Line {
    User(MessageLine),
    Assistant(MessageLine),
    Attachment(AttachmentLine),
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Envelope {
    uuid: String,
    session_id: String,
    cwd: String,
    #[serde(with = "time::serde::rfc3339")]
    timestamp: OffsetDateTime,
    #[serde(default)]
    is_sidechain: bool,
    #[serde(default)]
    is_meta: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct MessageLine {
    #[serde(flatten)]
    envelope: Envelope,
    prompt_source: Option<String>,
    message: MessageBody,
}

#[derive(Deserialize)]
struct MessageBody {
    content: Content,
}

#[derive(Deserialize)]
struct AttachmentLine {
    #[serde(flatten)]
    envelope: Envelope,
    attachment: Attachment,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Attachment {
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
enum Content {
    Text(String),
    Blocks(Vec<Block>),
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Block {
    Text {
        text: String,
    },
    #[serde(other)]
    Other,
}

impl Content {
    fn into_text(self) -> String {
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

pub fn read_line(line: &[u8]) -> Result<Option<Message>, serde_json::Error> {
    let (envelope, kind) = match serde_json::from_slice(line)? {
        Line::User(line) => {
            let typed = line
                .prompt_source
                .is_some_and(|source| TYPED_SOURCES.contains(&source.as_str()));
            (line.envelope, user_kind(line.message.content.into_text(), typed))
        }
        Line::Assistant(line) => {
            let text = line.message.content.into_text();
            (
                line.envelope,
                (!text.is_empty()).then_some(MessageKind::Assistant(text)),
            )
        }
        Line::Attachment(AttachmentLine {
            envelope,
            attachment:
                Attachment::QueuedCommand {
                    human_turn: true,
                    prompt,
                },
        }) => (envelope, user_kind(prompt.into_text(), true)),
        Line::Attachment(_) | Line::Other => return Ok(None),
    };
    if envelope.is_sidechain || envelope.is_meta {
        return Ok(None);
    }
    Ok(kind.map(|kind| Message {
        uuid: envelope.uuid,
        session_id: envelope.session_id,
        project: envelope.cwd,
        at: envelope.timestamp.to_offset(UtcOffset::UTC),
        kind,
    }))
}

fn user_kind(text: String, typed: bool) -> Option<MessageKind> {
    let text = text.trim();
    let starts_with_any = |tags: &[&str]| tags.iter().any(|tag| text.starts_with(tag));
    if starts_with_any(&COMMAND_TAGS) || (typed && SLASH_COMMAND.is_match(text)) {
        Some(MessageKind::Command)
    } else if typed && !starts_with_any(&COMMAND_OUTPUT_TAGS) {
        Some(MessageKind::Typed(without_hidden_text(text)))
    } else {
        None
    }
}

fn without_hidden_text(text: &str) -> String {
    HIDDEN_TAGS
        .iter()
        .fold(text.to_string(), |text, tag| without_tag(&text, tag))
        .trim()
        .to_string()
}

fn without_tag(text: &str, tag: &str) -> String {
    let opening = format!("<{tag}");
    let mut kept = String::new();
    let mut rest = text;
    while let Some(start) = rest.find(&opening) {
        let (before, tagged) = rest.split_at(start);
        kept.push_str(before);
        match hidden_length(tagged, tag) {
            Some(length) => rest = &tagged[length..],
            None => {
                kept.push_str(&opening);
                rest = &tagged[opening.len()..];
            }
        }
    }
    kept + rest
}

// The closing tag repeats the opening tag's id, so a bare closing tag inside the paste doesn't end it.
fn hidden_length(tagged: &str, tag: &str) -> Option<usize> {
    let opening_end = tagged.find('>')? + 1;
    let body = &tagged[opening_end..];
    [format!("</{}", &tagged[1..opening_end]), format!("</{tag}>")]
        .iter()
        .find_map(|closing| body.find(closing).map(|start| opening_end + start + closing.len()))
}
