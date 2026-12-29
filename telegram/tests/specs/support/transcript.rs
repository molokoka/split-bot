// A readable rendering of the current chat window: edits show their latest text where the message
// was first sent, and deleted messages are gone, as someone scrolling up would find.
use std::collections::BTreeMap;

use split_telegram::api::{InlineKeyboardMarkup, InputRichMessage, RichBlock, RichBlockTable};
use split_telegram::text::{kt_is_blank, kt_lines, utf16_len};

#[derive(Clone, Debug, PartialEq)]
pub enum ChatEvent {
    BotSent {
        message_id: i64,
        text: Option<String>,
        rich_message: Option<InputRichMessage>,
        keyboard: Option<InlineKeyboardMarkup>,
        is_force_reply: bool,
    },
    BotEdited {
        message_id: i64,
        text: Option<String>,
        rich_message: Option<InputRichMessage>,
        keyboard: Option<InlineKeyboardMarkup>,
    },
    BotDeleted {
        message_id: i64,
    },
    UserSent {
        actor: String,
        text: String,
        reply_to_message_id: Option<i64>,
    },
    UserTapped {
        actor: String,
        button_label: String,
        message_id: i64,
    },
    BotAlerted {
        actor: Option<String>,
        text: String,
    },
}

pub fn bot_sent(message_id: i64, text: &str) -> ChatEvent {
    ChatEvent::BotSent {
        message_id,
        text: Some(text.into()),
        rich_message: None,
        keyboard: None,
        is_force_reply: false,
    }
}

pub type ShowHtml = fn(&str) -> Vec<String>;

const CONTINUATION_INDENT: &str = "     ";

struct MessageState {
    text: Option<String>,
    rich_message: Option<InputRichMessage>,
    keyboard: Option<InlineKeyboardMarkup>,
    is_force_reply: bool,
}

fn fold_message_states(events: &[ChatEvent]) -> BTreeMap<i64, MessageState> {
    let mut states = BTreeMap::new();
    for event in events {
        match event {
            ChatEvent::BotSent {
                message_id,
                text,
                rich_message,
                keyboard,
                is_force_reply,
            } => {
                states.insert(
                    *message_id,
                    MessageState {
                        text: text.clone(),
                        rich_message: rich_message.clone(),
                        keyboard: keyboard.clone(),
                        is_force_reply: *is_force_reply,
                    },
                );
            }
            ChatEvent::BotEdited {
                message_id,
                text,
                rich_message,
                keyboard,
            } => {
                if let Some(state) = states.get_mut(message_id) {
                    if text.is_some() {
                        state.text = text.clone();
                        state.rich_message = None;
                    }
                    if rich_message.is_some() {
                        state.rich_message = rich_message.clone();
                        state.text = None;
                    }
                    state.keyboard = keyboard.clone();
                }
            }
            ChatEvent::BotDeleted { message_id } => {
                states.remove(message_id);
            }
            _ => {}
        }
    }
    states
}

// tail keeps only the last n entries; one entry is one message or one thing a person did.
pub fn render_chat(events: &[ChatEvent], tail: Option<usize>) -> String {
    render_chat_as(events, tail, html_source)
}

pub fn render_chat_as(events: &[ChatEvent], tail: Option<usize>, show_html: ShowHtml) -> String {
    let latest = fold_message_states(events);
    let entries: Vec<String> = events
        .iter()
        .filter_map(|event| match event {
            ChatEvent::BotSent { message_id, .. } => latest
                .get(message_id)
                .map(|it| render_bot_message(*message_id, it, show_html)),
            ChatEvent::UserSent {
                actor,
                text,
                reply_to_message_id,
            } => {
                let prefix = reply_to_message_id.map(|id| format!("↳#{id} ")).unwrap_or_default();
                Some(format!("[{actor}] {prefix}{text}"))
            }
            ChatEvent::UserTapped {
                actor,
                button_label,
                message_id,
            } => Some(format!("[{actor}] taps [{button_label}] on #{message_id}")),
            ChatEvent::BotAlerted { actor: None, text } => Some(format!("(alert: \"{text}\")")),
            ChatEvent::BotAlerted {
                actor: Some(actor),
                text,
            } => Some(format!("(alert to {actor}: \"{text}\")")),
            ChatEvent::BotEdited { .. } | ChatEvent::BotDeleted { .. } => None,
        })
        .collect();
    let start = tail.map_or(0, |n| entries.len().saturating_sub(n));
    entries[start..].join("\n")
}

fn indented(line: &str) -> String {
    if kt_is_blank(line) {
        String::new()
    } else {
        format!("{CONTINUATION_INDENT}{line}")
    }
}

fn render_bot_message(message_id: i64, state: &MessageState, show_html: ShowHtml) -> String {
    let header = if state.is_force_reply {
        format!("#{message_id} bot (force reply):")
    } else {
        format!("#{message_id} bot:")
    };
    let mut lines = Vec::new();
    if let Some(rich) = &state.rich_message {
        lines.push(header);
        lines.extend(render_rich_message(rich, show_html).iter().map(|it| indented(it)));
    } else {
        let body: Vec<&str> = state.text.as_deref().map(kt_lines).unwrap_or_default();
        match body.split_first() {
            None => lines.push(header),
            Some((first, rest)) => {
                lines.push(format!("{header} {first}"));
                lines.extend(rest.iter().map(|it| indented(it)));
            }
        }
    }
    if let Some(keyboard) = &state.keyboard {
        for row in &keyboard.inline_keyboard {
            let labels: Vec<String> = row.iter().map(|it| format!("[{}]", it.text)).collect();
            lines.push(format!("{CONTINUATION_INDENT}{}", labels.join(" ")));
        }
    }
    lines.join("\n")
}

fn html_source(html: &str) -> Vec<String> {
    kt_lines(html).into_iter().map(str::to_string).collect()
}

fn render_rich_message(rich: &InputRichMessage, show_html: ShowHtml) -> Vec<String> {
    let lines = |text| kt_lines(text).into_iter().map(str::to_string).collect();
    match rich {
        InputRichMessage::Html(html) => show_html(html),
        InputRichMessage::Blocks(blocks) => blocks
            .iter()
            .flat_map(|block| match block {
                RichBlock::Paragraph { text } => lines(text),
                RichBlock::Table(table) => render_table(table),
            })
            .collect(),
    }
}

// Every column is as wide as its widest cell line; a multiline cell spreads over its row's lines.
pub fn render_table(table: &RichBlockTable) -> Vec<String> {
    let rows: Vec<Vec<Vec<&str>>> = table
        .cells
        .iter()
        .map(|row| row.iter().map(|cell| kt_lines(&cell.text)).collect())
        .collect();
    let column_count = rows.iter().map(Vec::len).max().unwrap_or(0);
    let widths: Vec<usize> = (0..column_count)
        .map(|column| {
            rows.iter()
                .map(|row| {
                    row.get(column)
                        .map_or(0, |lines| lines.iter().map(|it| utf16_len(it)).max().unwrap_or(0))
                })
                .max()
                .unwrap_or(0)
        })
        .collect();
    let mut out = Vec::new();
    for row in &rows {
        let height = row.iter().map(Vec::len).max().unwrap_or(0);
        for line in 0..height {
            let cells: Vec<String> = (0..column_count)
                .map(|column| {
                    let text = row.get(column).and_then(|it| it.get(line)).copied().unwrap_or("");
                    format!("{text}{}", " ".repeat(widths[column] - utf16_len(text)))
                })
                .collect();
            out.push(format!("| {} |", cells.join(" | ")));
        }
    }
    out
}

pub fn button_label_on(events: &[ChatEvent], message_id: i64, callback_data: &str) -> Option<String> {
    fold_message_states(events)
        .get(&message_id)?
        .keyboard
        .as_ref()?
        .inline_keyboard
        .iter()
        .flatten()
        .find(|it| it.callback_data.as_deref() == Some(callback_data))
        .map(|it| it.text.clone())
}

pub fn html_messages(events: &[ChatEvent]) -> Vec<(i64, String)> {
    fold_message_states(events)
        .into_iter()
        .filter_map(|(message_id, state)| match state.rich_message {
            Some(InputRichMessage::Html(html)) => Some((message_id, html)),
            _ => None,
        })
        .collect()
}

// Message id to callback data, oldest first; more than one means two open flows show the label.
pub fn visible_buttons(events: &[ChatEvent], label: &str) -> Vec<(i64, String)> {
    fold_message_states(events)
        .iter()
        .flat_map(|(message_id, state)| {
            state
                .keyboard
                .iter()
                .flat_map(|it| it.inline_keyboard.iter().flatten())
                .filter(|button| button.text == label)
                .filter_map(|button| button.callback_data.clone().map(|data| (*message_id, data)))
                .collect::<Vec<_>>()
        })
        .collect()
}

pub fn newest_force_reply_prompt(events: &[ChatEvent]) -> Option<i64> {
    fold_message_states(events)
        .iter()
        .filter(|(_, it)| it.is_force_reply)
        .map(|(id, _)| *id)
        .max()
}
