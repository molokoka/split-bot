use std::sync::LazyLock;

use regex::Regex;
use time::{OffsetDateTime, UtcOffset};

use crate::hidden_text::without_hidden_text;
use crate::wire::{Attachment, AttachmentLine, Line};

const TYPED_SOURCES: [&str; 3] = ["typed", "queued", "suggestion_accepted"];
const COMMAND_TAGS: [&str; 3] = ["<command-name>", "<command-message>", "<bash-input>"];
const COMMAND_OUTPUT_TAGS: [&str; 4] = [
    "<local-command-",
    "<bash-stdout>",
    "<bash-stderr>",
    "<task-notification>",
];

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
