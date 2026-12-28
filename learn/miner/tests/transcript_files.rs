mod common;

use common::{Transcripts, typed};
use learn_miner::mine;
use time::macros::date;

#[test]
fn skips_files_that_are_not_directly_in_a_project_directory() {
    let transcripts = Transcripts::new();
    let line = typed("what is a crate?").to_string();
    transcripts.file("stray.jsonl", &line);
    transcripts.file("-home-me-shop/notes.txt", &line);
    transcripts.file("-home-me-shop/session-a/subagents/agent.jsonl", &line);
    assert!(transcripts.questions().is_empty());
}

#[test]
fn ignores_line_types_it_does_not_know() {
    let transcripts = Transcripts::new();
    transcripts.file(
        "-home-me-shop/session-a.jsonl",
        "{\"type\":\"mode\",\"timestamp\":7,\"message\":\"plan\"}\n\n{\"type\":\"attachment\",\"uuid\":\"u1\",\"sessionId\":\"session-a\",\"cwd\":\"/home/me/shop\",\"timestamp\":\"2026-12-26T10:00:00.000Z\",\"attachment\":{\"type\":\"new\",\"prompt\":3}}\n",
    );
    let mining = transcripts.mine_with(&[]);
    assert!(mining.mined_day.exchanges.is_empty());
    assert!(mining.unreadable_lines.is_empty());
}

#[test]
fn reports_a_broken_line_and_reads_the_rest() {
    let mut transcripts = Transcripts::new();
    transcripts.session("session-b", &[typed("what is a crate?")]);
    transcripts.file("-home-me-shop/session-a.jsonl", "{\"type\":\"user\",\"mess");
    let mining = transcripts.mine_with(&[]);
    assert_eq!(mining.mined_day.exchanges.len(), 1);
    assert_eq!(mining.unreadable_lines.len(), 1);
    assert!(
        mining.unreadable_lines[0].contains("session-a.jsonl:1"),
        "{}",
        mining.unreadable_lines[0]
    );
}

#[test]
fn fails_when_the_projects_directory_is_missing() {
    let transcripts = Transcripts::new();
    let error = mine(&transcripts.path().join("nowhere"), date!(2026 - 12 - 26), &[]).unwrap_err();
    assert!(error.to_string().contains("nowhere"), "{error}");
}
