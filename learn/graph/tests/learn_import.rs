mod common;

use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};

use common::*;

fn learn_import(args: &[&str], input: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_learn-import"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let _ = child.stdin.take().unwrap().write_all(input.as_bytes());
    child.wait_with_output().unwrap()
}

fn import_into(path: &Path, input: &str) -> Output {
    learn_import(&["--db", path.to_str().unwrap()], input)
}

#[test]
fn loads_the_day_and_prints_every_known_term() {
    let t = test_database();
    import(&t, &day_file("2026-12-25", vec![a_concept("npm-ci")], vec![]));

    let output = import_into(&t.path, &day_file("2026-12-26", vec![a_concept("lock-file")], vec![]));

    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "{\"terms\":[{\"slug\":\"lock-file\",\"term\":\"lock file\"},{\"slug\":\"npm-ci\",\"term\":\"npm ci\"}]}\n"
    );
}

#[test]
fn an_empty_day_prints_an_empty_term_list() {
    let t = test_database();

    let output = import_into(&t.path, &day_file("2026-12-26", vec![], vec![]));

    assert!(output.status.success(), "{output:?}");
    assert_eq!(String::from_utf8(output.stdout).unwrap(), "{\"terms\":[]}\n");
}

#[test]
fn a_refused_file_fails_with_the_reason_and_prints_no_terms() {
    let t = test_database();

    let output = import_into(&t.path, "not json");

    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert!(
        String::from_utf8(output.stderr)
            .unwrap()
            .contains("not a distilled day")
    );
}

#[test]
fn a_call_without_a_database_prints_the_usage() {
    for args in [&[][..], &["--db"], &["--database", "x"]] {
        let output = learn_import(args, "");

        assert!(!output.status.success());
        assert!(
            String::from_utf8(output.stderr)
                .unwrap()
                .contains("usage: learn-import --db PATH < distilled-day.json")
        );
    }
}
