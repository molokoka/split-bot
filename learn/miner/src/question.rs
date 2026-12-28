use std::sync::LazyLock;

use regex::Regex;

const LONGEST_QUESTION: usize = 1_500;
const EDITOR_REVIEW: &str = "Code review comments from my editor";

static URL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"https?://\S*[^\s?]").unwrap());
static ASKING_PHRASE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)\b(what\s+(is|are|does|do)|what['’]?s|why|explain|how\s+(does|do|to)|difference\s+between|(don['’]?t|do\s+not)\s+get\s+it)\b",
    )
    .unwrap()
});

pub fn is_question(text: &str) -> bool {
    !text.starts_with(EDITOR_REVIEW)
        && text.chars().count() <= LONGEST_QUESTION
        && (ASKING_PHRASE.is_match(text) || URL.replace_all(text, "").contains('?'))
}
