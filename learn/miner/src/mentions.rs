use std::collections::BTreeMap;

use learn_core::contracts::{Mention, Term};
use regex::Regex;

use crate::transcript::{Message, MessageKind};

pub struct MentionCounter<'a> {
    matchers: Vec<TermMatcher<'a>>,
    by_term_and_session: BTreeMap<(&'a str, String), Mention>,
}

impl<'a> MentionCounter<'a> {
    pub fn new(terms: &'a [Term]) -> Self {
        Self {
            matchers: terms.iter().filter_map(TermMatcher::new).collect(),
            by_term_and_session: BTreeMap::new(),
        }
    }

    pub fn add(&mut self, message: &Message) {
        let (MessageKind::Typed(text) | MessageKind::Assistant(text)) = &message.kind else {
            return;
        };
        for matcher in &self.matchers {
            let count = matcher.count(text);
            if count == 0 {
                continue;
            }
            self.by_term_and_session
                .entry((matcher.slug, message.session_id.clone()))
                .or_insert_with(|| Mention {
                    slug: matcher.slug.to_string(),
                    session_id: message.session_id.clone(),
                    project: message.project.clone(),
                    count: 0,
                })
                .count += count;
        }
    }

    pub fn into_mentions(self) -> Vec<Mention> {
        self.by_term_and_session.into_values().collect()
    }
}

struct TermMatcher<'a> {
    slug: &'a str,
    pattern: Regex,
}

impl<'a> TermMatcher<'a> {
    fn new(term: &'a Term) -> Option<Self> {
        let words: Vec<String> = term.term.split_whitespace().map(regex::escape).collect();
        if words.is_empty() {
            return None;
        }
        let pattern = Regex::new(&format!("(?i){}", words.join(r"\s+"))).ok()?;
        Some(Self {
            slug: &term.slug,
            pattern,
        })
    }

    // \b would never match after a term like "C++", so the neighbouring characters are checked by hand.
    fn count(&self, text: &str) -> u32 {
        self.pattern
            .find_iter(text)
            .filter(|found| {
                !text[..found.start()].ends_with(is_word_character)
                    && !text[found.end()..].starts_with(is_word_character)
            })
            .count() as u32
    }
}

fn is_word_character(character: char) -> bool {
    character.is_alphanumeric() || character == '_'
}
