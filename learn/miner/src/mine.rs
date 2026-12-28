use std::collections::{BTreeMap, HashSet};
use std::io;
use std::path::{Path, PathBuf};

use time::format_description::well_known::Rfc3339;
use time::{Date, OffsetDateTime};

use crate::mentions::{Term, TermMatcher};
use crate::mined_day::{Exchange, Mention, MinedDay};
use crate::question::is_question;
use crate::transcript::{Message, MessageKind, read_line};

const LONGEST_ANSWER: usize = 6_000;

#[derive(Debug)]
pub struct Mining {
    pub mined_day: MinedDay,
    pub unreadable_lines: Vec<String>,
}

#[derive(Debug, thiserror::Error)]
#[error("cannot read {}: {source}", path.display())]
pub struct MineError {
    path: PathBuf,
    source: io::Error,
}

struct OpenExchange {
    asked_at: OffsetDateTime,
    already_seen: bool,
    exchange: Exchange,
}

pub fn mine(projects_dir: &Path, day: Date, terms: &[Term]) -> Result<Mining, MineError> {
    let matchers: Vec<TermMatcher> = terms.iter().filter_map(TermMatcher::new).collect();
    let mut seen = HashSet::new();
    let mut unreadable_lines = Vec::new();
    let mut exchanges = Vec::new();
    let mut mentions = BTreeMap::new();

    for path in transcript_files(projects_dir)? {
        let messages = read_messages(&path, &mut unreadable_lines)?;
        // A forked session starts with a copy of its parent's lines, under the same uuids.
        let copied: HashSet<&str> = messages
            .iter()
            .map(|message| message.uuid.as_str())
            .filter(|uuid| seen.contains(*uuid))
            .collect();
        exchanges.extend(
            exchanges_of(&messages, &copied)
                .into_iter()
                .filter(|open| open.asked_at.date() == day && !open.already_seen),
        );
        let fresh = messages
            .iter()
            .filter(|m| m.at.date() == day && !copied.contains(m.uuid.as_str()));
        count_mentions(fresh, &matchers, &mut mentions);
        seen.extend(messages.into_iter().map(|message| message.uuid));
    }

    exchanges.sort_by_key(|open| open.asked_at);
    Ok(Mining {
        mined_day: MinedDay {
            day: day.to_string(),
            exchanges: exchanges.into_iter().map(|open| open.exchange).collect(),
            mentions: mentions.into_values().collect(),
        },
        unreadable_lines,
    })
}

fn transcript_files(projects_dir: &Path) -> Result<Vec<PathBuf>, MineError> {
    let mut files = Vec::new();
    for project in entries(projects_dir)?.into_iter().filter(|path| path.is_dir()) {
        files.extend(
            entries(&project)?
                .into_iter()
                .filter(|path| path.is_file() && path.extension().is_some_and(|extension| extension == "jsonl")),
        );
    }
    files.sort();
    Ok(files)
}

fn entries(directory: &Path) -> Result<Vec<PathBuf>, MineError> {
    std::fs::read_dir(directory)
        .and_then(|entries| entries.map(|entry| entry.map(|entry| entry.path())).collect())
        .map_err(|source| MineError {
            path: directory.to_path_buf(),
            source,
        })
}

fn read_messages(path: &Path, unreadable_lines: &mut Vec<String>) -> Result<Vec<Message>, MineError> {
    let bytes = std::fs::read(path).map_err(|source| MineError {
        path: path.to_path_buf(),
        source,
    })?;
    let mut messages = Vec::new();
    for (index, line) in bytes.split(|byte| *byte == b'\n').enumerate() {
        if line.trim_ascii().is_empty() {
            continue;
        }
        match read_line(line) {
            Ok(message) => messages.extend(message),
            Err(error) => unreadable_lines.push(format!("{}:{}: {error}", path.display(), index + 1)),
        }
    }
    Ok(messages)
}

fn exchanges_of(messages: &[Message], copied: &HashSet<&str>) -> Vec<OpenExchange> {
    let mut exchanges: Vec<OpenExchange> = Vec::new();
    let mut answering = false;
    for message in messages {
        match &message.kind {
            MessageKind::Typed(text) => {
                answering = is_question(text);
                if answering {
                    exchanges.push(OpenExchange {
                        asked_at: message.at,
                        already_seen: copied.contains(message.uuid.as_str()),
                        exchange: Exchange {
                            session_id: message.session_id.clone(),
                            project: message.project.clone(),
                            position: exchanges.len(),
                            asked_at: whole_seconds(message.at),
                            question: text.clone(),
                            answer: String::new(),
                        },
                    });
                }
            }
            MessageKind::Command => answering = false,
            MessageKind::Assistant(text) => {
                if let Some(open) = exchanges.last_mut().filter(|_| answering) {
                    append_answer(&mut open.exchange.answer, text);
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

fn count_mentions<'a>(
    messages: impl Iterator<Item = &'a Message>,
    matchers: &[TermMatcher],
    mentions: &mut BTreeMap<(String, String), Mention>,
) {
    for message in messages {
        let (MessageKind::Typed(text) | MessageKind::Assistant(text)) = &message.kind else {
            continue;
        };
        for matcher in matchers {
            let count = matcher.count(text);
            if count == 0 {
                continue;
            }
            mentions
                .entry((matcher.slug.to_string(), message.session_id.clone()))
                .or_insert_with(|| Mention {
                    slug: matcher.slug.to_string(),
                    session_id: message.session_id.clone(),
                    project: message.project.clone(),
                    count: 0,
                })
                .count += count;
        }
    }
}

fn whole_seconds(at: OffsetDateTime) -> String {
    at.replace_nanosecond(0).unwrap().format(&Rfc3339).unwrap()
}
