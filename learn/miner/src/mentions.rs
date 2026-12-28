use regex::Regex;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct TermList {
    pub terms: Vec<Term>,
}

#[derive(Debug, Deserialize)]
pub struct Term {
    pub slug: String,
    pub term: String,
}

pub struct TermMatcher<'a> {
    pub slug: &'a str,
    pattern: Regex,
}

impl<'a> TermMatcher<'a> {
    pub fn new(term: &'a Term) -> Option<Self> {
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
    pub fn count(&self, text: &str) -> usize {
        self.pattern
            .find_iter(text)
            .filter(|found| {
                !text[..found.start()].ends_with(is_word_character)
                    && !text[found.end()..].starts_with(is_word_character)
            })
            .count()
    }
}

fn is_word_character(character: char) -> bool {
    character.is_alphanumeric() || character == '_'
}
