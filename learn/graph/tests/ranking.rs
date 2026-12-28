mod common;

use common::*;
use learn_core::schedule::Step;
use learn_graph::{ConceptRepository, ConceptStatus, RankedConcept, SqliteConceptRepository};

fn ranked(t: &TestDatabase) -> Vec<RankedConcept> {
    SqliteConceptRepository::new(t.db.clone()).ranked().unwrap()
}

fn order(t: &TestDatabase) -> Vec<String> {
    ranked(t).into_iter().map(|it| it.slug).collect()
}

fn familiarity(t: &TestDatabase, slug: &str) -> f64 {
    ranked(t).into_iter().find(|it| it.slug == slug).unwrap().familiarity
}

fn fixture_graph() -> TestDatabase {
    let t = test_database();
    import(
        &t,
        &day_file(
            "2026-12-26",
            vec![
                a_concept("npm-ci"),
                asked_after("lock-file", "npm-ci"),
                asked_after("semver", "lock-file"),
                a_concept("zod"),
            ],
            vec![mention("lock-file", "s1", "/split", 4)],
        ),
    );
    import(
        &t,
        &day_file("2026-12-27", vec![], vec![mention("lock-file", "s2", "/other", 2)]),
    );
    t
}

#[test]
fn a_row_sums_usage_and_connections() {
    let t = fixture_graph();

    assert_eq!(
        ranked(&t)[0],
        RankedConcept {
            slug: "lock-file".into(),
            term: "lock file".into(),
            status: ConceptStatus::Candidate,
            usage: 7,
            projects: 2,
            days: 2,
            connections: 2,
            familiarity: 0.0,
            priority: 9.0,
        }
    );
}

#[test]
fn used_and_connected_concepts_come_first_and_ties_go_by_slug() {
    assert_eq!(order(&fixture_graph()), vec!["lock-file", "npm-ci", "semver", "zod"]);
}

#[test]
fn a_concept_sinks_as_it_becomes_familiar() {
    let t = fixture_graph();

    add_card(&t, "npm-ci", 3);
    SqliteConceptRepository::new(t.db.clone())
        .set_status("lock-file", ConceptStatus::Known)
        .unwrap();

    assert_eq!(order(&t), vec!["semver", "zod", "npm-ci", "lock-file"]);
}

#[test]
fn familiarity_is_the_best_cards_step_over_the_last_step() {
    let t = fixture_graph();
    assert_eq!(familiarity(&t, "npm-ci"), 0.0);

    add_card(&t, "npm-ci", 0);
    assert_eq!(familiarity(&t, "npm-ci"), 0.0);
    add_card(&t, "npm-ci", 3);
    add_card(&t, "npm-ci", 1);
    assert_eq!(familiarity(&t, "npm-ci"), 0.75);
    add_card(&t, "npm-ci", 4);
    assert_eq!(familiarity(&t, "npm-ci"), 1.0);
}

#[test]
fn the_view_counts_the_steps_of_the_schedule() {
    let t = fixture_graph();
    let last = Step::LAST.index();

    for step in 0..=last {
        add_card(&t, "npm-ci", i64::from(step));
        assert_eq!(familiarity(&t, "npm-ci"), f64::from(step) / f64::from(last));
    }
}

#[test]
fn a_known_concept_is_fully_familiar_whatever_its_cards_say() {
    let t = fixture_graph();
    add_card(&t, "npm-ci", 1);

    SqliteConceptRepository::new(t.db.clone())
        .set_status("npm-ci", ConceptStatus::Known)
        .unwrap();

    assert_eq!(familiarity(&t, "npm-ci"), 1.0);
}

#[test]
fn deciding_on_an_unknown_concept_is_an_error() {
    let t = test_database();

    let error = SqliteConceptRepository::new(t.db.clone())
        .set_status("missing", ConceptStatus::Kept)
        .unwrap_err();

    assert_eq!(error.to_string(), "unknown concept: missing");
}
