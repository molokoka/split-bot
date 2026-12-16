// Kotlin's String semantics where Rust's differ: whitespace, line splitting, UTF-16 lengths and ordering.
use std::cmp::Ordering;

// Kotlin's Char.isWhitespace: Java's isWhitespace plus isSpaceChar.
pub fn kt_is_whitespace(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n'
            | '\u{b}'
            | '\u{c}'
            | '\r'
            | '\u{1c}'..='\u{1f}'
            | ' '
            | '\u{a0}'
            | '\u{1680}'
            | '\u{2000}'..='\u{200a}'
            | '\u{2028}'
            | '\u{2029}'
            | '\u{202f}'
            | '\u{205f}'
            | '\u{3000}'
    )
}

pub fn kt_trim(text: &str) -> &str {
    text.trim_matches(kt_is_whitespace)
}

pub fn kt_is_blank(text: &str) -> bool {
    text.chars().all(kt_is_whitespace)
}

pub fn kt_lines(text: &str) -> Vec<&str> {
    let mut lines = Vec::new();
    let mut start = 0;
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'\n' => {
                lines.push(&text[start..i]);
                start = i + 1;
            }
            b'\r' => {
                lines.push(&text[start..i]);
                if bytes.get(i + 1) == Some(&b'\n') {
                    i += 1;
                }
                start = i + 1;
            }
            _ => {}
        }
        i += 1;
    }
    lines.push(&text[start..]);
    lines
}

pub fn utf16_len(text: &str) -> usize {
    text.encode_utf16().count()
}

pub fn kt_cmp(a: &str, b: &str) -> Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

// Kotlin's take(n), counted in UTF-16 units; a split surrogate pair is dropped rather than broken.
pub fn kt_take(text: &str, n: usize) -> &str {
    let mut units = 0;
    for (index, c) in text.char_indices() {
        units += c.len_utf16();
        if units > n {
            return &text[..index];
        }
    }
    text
}
