use std::process::{Command, Output};

use serde_json::{Value, json};

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures");
const SESSION: &str = "11111111-aaaa-4bbb-8ccc-222222222222";

fn learn_mine(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_learn-mine"))
        .args(args)
        .output()
        .unwrap()
}

fn expected(mentions: Value) -> Value {
    json!({
        "day": "2026-12-26",
        "exchanges": [{
            "session_id": SESSION,
            "project": "/home/me/shop",
            "position": 0,
            "asked_at": "2026-12-26T18:30:52Z",
            "question": "what is lock file ?",
            "answer": "A lock file records the exact version of every package."
        }],
        "mentions": mentions
    })
}

#[test]
fn prints_the_mined_day() {
    let output = learn_mine(&["--day", "2026-12-26", "--projects-dir", &format!("{FIXTURES}/projects")]);
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        serde_json::from_slice::<Value>(&output.stdout).unwrap(),
        expected(json!([]))
    );
}

#[test]
fn counts_the_mentions_of_the_given_terms() {
    let output = learn_mine(&[
        "--day",
        "2026-12-26",
        "--terms",
        &format!("{FIXTURES}/terms.json"),
        "--projects-dir",
        &format!("{FIXTURES}/projects"),
    ]);
    assert!(output.status.success(), "{output:?}");
    let mentions = json!([{ "slug": "lock-file", "session_id": SESSION, "project": "/home/me/shop", "count": 2 }]);
    assert_eq!(
        serde_json::from_slice::<Value>(&output.stdout).unwrap(),
        expected(mentions)
    );
}

#[test]
fn reads_the_claude_projects_in_the_home_directory_by_default() {
    let home = tempfile::tempdir().unwrap();
    let project = home.path().join(".claude/projects/-home-me-shop");
    std::fs::create_dir_all(&project).unwrap();
    let name = format!("{SESSION}.jsonl");
    std::fs::copy(format!("{FIXTURES}/projects/-home-me-shop/{name}"), project.join(name)).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_learn-mine"))
        .args(["--day", "2026-12-26"])
        .env("HOME", home.path())
        .output()
        .unwrap();
    assert_eq!(
        serde_json::from_slice::<Value>(&output.stdout).unwrap(),
        expected(json!([]))
    );
}

#[test]
fn refuses_wrong_arguments_and_prints_nothing_on_stdout() {
    for args in [
        &[][..],
        &["--day"],
        &["--day", "26.12.2026"],
        &["--day", "2026-12-26", "--verbose"],
        &["--day", "2026-12-26", "--terms", "/nowhere/terms.json"],
    ] {
        let output = learn_mine(args);
        assert!(!output.status.success(), "{args:?}");
        assert!(output.stdout.is_empty(), "{args:?}");
        assert!(!output.stderr.is_empty(), "{args:?}");
    }
}
