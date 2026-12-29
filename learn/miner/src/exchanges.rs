use learn_core::contracts::Exchange;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use crate::question::is_question;
use crate::transcript::{Message, MessageKind};

const LONGEST_ANSWER: usize = 6_000;

pub fn exchanges_of(messages: &[Message]) -> Vec<(&Message, Exchange)> {
    let mut exchanges: Vec<(&Message, Exchange)> = Vec::new();
    let mut answering = false;
    for message in messages {
        match &message.kind {
            MessageKind::Typed(text) => {
                answering = is_question(text);
                if answering {
                    let exchange = Exchange {
                        session_id: message.session_id.clone(),
                        project: message.project.clone(),
                        position: exchanges.len() as u32,
                        asked_at: whole_seconds(message.at),
                        question: text.clone(),
                        answer: String::new(),
                    };
                    exchanges.push((message, exchange));
                }
            }
            MessageKind::Command => answering = false,
            MessageKind::Assistant(text) => {
                if let Some((_, exchange)) = exchanges.last_mut().filter(|_| answering) {
                    append_answer(&mut exchange.answer, text);
                }
            }
        }
    }
    exchanges
}

fn append_answer(answer: &mut String, text: &str) {
    if !answer.is_empty() {
        answer.push_str("\n\n");
    }
    answer.push_str(text);
    if let Some((end, _)) = answer.char_indices().nth(LONGEST_ANSWER) {
        answer.truncate(end);
    }
}

fn whole_seconds(at: OffsetDateTime) -> String {
    at.replace_nanosecond(0).unwrap().format(&Rfc3339).unwrap()
}
