use std::collections::HashSet;
use std::path::Path;

use learn_core::contracts::{MinedDay, Term};
use time::Date;

use crate::exchanges::exchanges_of;
use crate::mentions::MentionCounter;
use crate::transcript::Message;
use crate::transcript_files::{MineError, read_messages, transcript_files};

#[derive(Debug)]
pub struct Mining {
    pub mined_day: MinedDay,
    pub unreadable_lines: Vec<String>,
}

pub fn mine(projects_dir: &Path, day: Date, terms: &[Term]) -> Result<Mining, MineError> {
    let mut unreadable_lines = Vec::new();
    let mut exchanges = Vec::new();
    let mut mentions = MentionCounter::new(terms);
    let mut seen: HashSet<String> = HashSet::new();

    for path in transcript_files(projects_dir)? {
        let messages = read_messages(&path, &mut unreadable_lines)?;
        // A forked session starts with a copy of its parent's lines, under the same uuids.
        let is_new_today = |message: &Message| message.at.date() == day && !seen.contains(&message.uuid);
        exchanges.extend(
            exchanges_of(&messages)
                .into_iter()
                .filter(|(question, _)| is_new_today(question))
                .map(|(question, exchange)| (question.at, exchange)),
        );
        for message in messages.iter().filter(|it| is_new_today(it)) {
            mentions.add(message);
        }
        seen.extend(messages.into_iter().map(|message| message.uuid));
    }

    exchanges.sort_by_key(|(asked_at, _)| *asked_at);
    Ok(Mining {
        mined_day: MinedDay {
            day,
            exchanges: exchanges.into_iter().map(|(_, exchange)| exchange).collect(),
            mentions: mentions.into_mentions(),
        },
        unreadable_lines,
    })
}
