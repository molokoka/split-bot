use std::cmp::Ordering;

use split_telegram::text::{kt_cmp, kt_is_blank, kt_lines, kt_take, kt_trim, utf16_len};

#[test]
fn trims_what_kotlin_counts_as_whitespace() {
    assert_eq!(kt_trim("\u{a0}\u{1c} dinner \t\u{3000}"), "dinner");
    assert_eq!(kt_trim("\u{85}dinner"), "\u{85}dinner");
}

#[test]
fn blank_means_empty_or_only_whitespace() {
    assert!(kt_is_blank(""));
    assert!(kt_is_blank(" \t\u{a0}"));
    assert!(!kt_is_blank(" x "));
}

#[test]
fn lines_split_on_every_line_terminator_kotlin_knows() {
    assert_eq!(kt_lines("a\nb\r\nc\rd"), vec!["a", "b", "c", "d"]);
    assert_eq!(kt_lines("a\n\nb"), vec!["a", "", "b"]);
    assert_eq!(kt_lines(""), vec![""]);
}

#[test]
fn lengths_count_utf16_units_like_kotlin_strings() {
    assert_eq!(utf16_len("—"), 1);
    assert_eq!(utf16_len("🧾"), 2);
}

#[test]
fn comparison_follows_utf16_code_units() {
    assert_eq!(kt_cmp("Bob", "alice"), Ordering::Less);
    // U+FF21 sorts before an emoji in UTF-8 order, but after its surrogate pair in UTF-16 order.
    assert_eq!(kt_cmp("\u{ff21}", "\u{1f600}"), Ordering::Greater);
}

#[test]
fn take_keeps_the_first_n_utf16_units() {
    assert_eq!(kt_take("abcdef1234567890", 8), "abcdef12");
    assert_eq!(kt_take("ab", 8), "ab");
    assert_eq!(kt_take("a🧾b", 2), "a");
}
