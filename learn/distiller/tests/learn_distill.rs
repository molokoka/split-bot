use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::{Value, json};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name)
}

fn learn_distill(stand_in_for_claude: &str, record_dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_learn-distill"))
        .args(args)
        .current_dir(fixture(""))
        .env("PATH", fixture(stand_in_for_claude))
        .env("RECORD_DIR", record_dir)
        .output()
        .unwrap()
}

#[test]
fn prints_the_distilled_day_from_what_claude_answers() {
    let record = tempfile::tempdir().unwrap();

    let output = learn_distill(
        "claude-answers",
        record.path(),
        &["--mined", "mined-day.json", "--terms", "terms.json"],
    );

    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let day: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(day["concepts"][0]["slug"], "lock-file");
    assert_eq!(day["concepts"][0]["difficulty"], 1);
    assert_eq!(day["mentions"][0]["count"], 4);
    let stdin = std::fs::read_to_string(record.path().join("stdin")).unwrap();
    assert!(stdin.contains("what is lock file ?"));
    assert!(stdin.contains("npm-ci"));
}

#[test]
fn claude_runs_without_tools_and_leaves_no_session_to_mine() {
    let record = tempfile::tempdir().unwrap();

    learn_distill("claude-answers", record.path(), &["--mined", "mined-day.json"]);

    let args = std::fs::read_to_string(record.path().join("args")).unwrap();
    assert_eq!(args, "-p\n--no-session-persistence\n--safe-mode\n--tools\n\n");
}

#[test]
fn a_failing_claude_fails_the_run_with_what_it_said() {
    let record = tempfile::tempdir().unwrap();

    let output = learn_distill("claude-fails", record.path(), &["--mined", "mined-day.json"]);

    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.contains("Not logged in"), "{stderr}");
    assert!(stderr.contains("run /login"), "{stderr}");
}

#[test]
fn an_empty_day_is_printed_without_running_claude() {
    let record = tempfile::tempdir().unwrap();

    let output = learn_distill("claude-fails", record.path(), &["--mined", "empty-day.json"]);

    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let day: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(day, json!({ "day": "2026-12-26", "concepts": [], "mentions": [] }));
}

#[test]
fn bad_arguments_and_unreadable_files_are_named() {
    let record = tempfile::tempdir().unwrap();
    for (args, expected) in [
        (vec![], "--mined"),
        (vec!["--mined"], "--mined"),
        (vec!["--day", "2026-12-26"], "--day"),
        (vec!["--mined", "absent.json"], "absent.json"),
        (vec!["--mined", "terms.json"], "terms.json"),
    ] {
        let output = learn_distill("claude-fails", record.path(), &args);

        assert!(!output.status.success());
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert!(stderr.contains(expected), "{args:?}: {stderr}");
    }
}
