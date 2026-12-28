mod common;

use common::{PROJECT, Transcripts, assistant, at, typed, user, with};
use serde_json::json;

const LOCK_FILE: (&str, &str) = ("lock-file", "lock file");

fn count(text: &str, term: &str) -> usize {
    Transcripts::of(&[assistant(text)])
        .mentions(&[("slug", term)])
        .first()
        .map_or(0, |mention| mention.2)
}

#[test]
fn has_no_mentions_without_terms() {
    assert!(Transcripts::of(&[typed("the lock file")]).mentions(&[]).is_empty());
}

#[test]
fn leaves_out_a_term_nobody_mentioned() {
    assert!(Transcripts::of(&[typed("hello")]).mentions(&[LOCK_FILE]).is_empty());
}

#[test]
fn counts_my_messages_and_the_assistants_text_per_session() {
    let mut transcripts = Transcripts::new();
    transcripts.session(
        "session-a",
        &[
            typed("update the lock file"),
            assistant("The lock file is a lock file."),
        ],
    );
    transcripts.session("session-b", &[typed("commit the lock file")]);
    assert_eq!(
        transcripts.mentions(&[LOCK_FILE]),
        [
            ("lock-file".into(), "session-a".into(), 3),
            ("lock-file".into(), "session-b".into(), 1)
        ]
    );
}

#[test]
fn ignores_case() {
    assert_eq!(count("Lock File, LOCK FILE", "lock file"), 2);
}

#[test]
fn matches_whole_words_only() {
    assert_eq!(count("zodiac, ezod, zod_schema, zod2 and zod.", "zod"), 1);
}

#[test]
fn counts_neighbouring_matches() {
    assert_eq!(count("zod zod zod", "zod"), 3);
}

#[test]
fn matches_a_term_that_ends_in_punctuation() {
    assert_eq!(count("C++ and (C++), not C++x", "C++"), 2);
}

#[test]
fn matches_a_term_broken_over_two_lines() {
    assert_eq!(count("the lock\nfile", "lock file"), 1);
}

#[test]
fn ignores_a_blank_term() {
    assert_eq!(count("some text", " "), 0);
}

#[test]
fn counts_only_the_mined_day() {
    let transcripts = Transcripts::of(&[
        at(typed("a lock file"), "2026-12-25T10:00:00.000Z"),
        typed("the lock file"),
    ]);
    assert_eq!(transcripts.mentions(&[LOCK_FILE])[0].2, 1);
}

#[test]
fn ignores_text_that_neither_i_nor_the_assistant_wrote() {
    let transcripts = Transcripts::of(&[
        user(json!([{ "type": "tool_result", "tool_use_id": "t1", "content": "lock file" }])),
        with(user(json!("lock file")), "isMeta", json!(true)),
        with(assistant("lock file"), "isSidechain", json!(true)),
        typed("see <pasted_content>lock file</pasted_content>"),
        typed("<command-name>/lock file</command-name>"),
    ]);
    assert!(transcripts.mentions(&[LOCK_FILE]).is_empty());
}

#[test]
fn counts_history_copied_into_a_forked_session_once() {
    let shared = with(typed("the lock file"), "uuid", json!("shared"));
    let mut transcripts = Transcripts::new();
    transcripts.session("session-a", std::slice::from_ref(&shared));
    transcripts.session("session-b", &[shared]);
    assert_eq!(
        transcripts.mentions(&[LOCK_FILE]),
        [("lock-file".into(), "session-a".into(), 1)]
    );
}

#[test]
fn names_the_project_where_the_term_first_came_up() {
    let transcripts = Transcripts::of(&[
        typed("the lock file"),
        with(typed("the lock file"), "cwd", json!("/home/me/other")),
    ]);
    let mentions = transcripts.mine_with(&[LOCK_FILE]).mined_day.mentions;
    assert_eq!((mentions.len(), mentions[0].project.as_str()), (1, PROJECT));
}
