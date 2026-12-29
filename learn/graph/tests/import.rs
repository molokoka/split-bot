mod common;

use common::*;
use learn_graph::{
    Concept, ConceptRepository, ConceptStatus, Sighting, SightingKind, SightingRepository, SqliteConceptRepository,
    SqliteSightingRepository, import_day, read_distilled_day,
};
use serde_json::json;
use time::macros::date;

fn rejection(t: &TestDatabase, file: &str) -> String {
    read_distilled_day(file)
        .and_then(|day| import_day(&t.db, &day))
        .unwrap_err()
        .to_string()
}

#[test]
fn a_new_concept_arrives_as_a_candidate() {
    let t = test_database();

    import(
        &t,
        r#"{
          "day": "2026-12-26",
          "concepts": [{
            "slug": "lock-file",
            "term": "lock file",
            "definition": "A file that records the exact version of every installed package.",
            "example": "package-lock.json in mobile/ pins zod to one version.",
            "difficulty": 2,
            "sightings": [
              { "session_id": "s1", "project": "/split", "asked_at": "2026-12-26T18:30:52Z" }
            ],
            "edges": []
          }],
          "mentions": []
        }"#,
    );

    assert_eq!(
        SqliteConceptRepository::new(t.db.clone()).find("lock-file").unwrap(),
        Some(Concept {
            slug: "lock-file".into(),
            term: "lock file".into(),
            definition: "A file that records the exact version of every installed package.".into(),
            example: "package-lock.json in mobile/ pins zod to one version.".into(),
            difficulty: 2,
            status: ConceptStatus::Candidate,
            created_day: date!(2026 - 12 - 26),
        })
    );
}

#[test]
fn questions_are_counted_per_session_and_kept_apart_from_mentions() {
    let t = test_database();
    let mut concept = a_concept("lock-file");
    concept["sightings"] = json!([
        sighting("s1", "/split"),
        sighting("s1", "/split"),
        sighting("s2", "/other")
    ]);

    import(
        &t,
        &day_file(
            "2026-12-26",
            vec![concept],
            vec![mention("lock-file", "s1", "/split", 4)],
        ),
    );

    let row = |session: &str, project: &str, kind, count| Sighting {
        concept: "lock-file".into(),
        session_id: session.into(),
        project: project.into(),
        day: date!(2026 - 12 - 26),
        kind,
        count,
    };
    assert_eq!(
        SqliteSightingRepository::new(t.db.clone())
            .list_by_concept("lock-file")
            .unwrap(),
        vec![
            row("s1", "/split", SightingKind::Asked, 2),
            row("s1", "/split", SightingKind::Mentioned, 4),
            row("s2", "/other", SightingKind::Asked, 1),
        ]
    );
}

#[test]
fn a_mention_counts_for_a_concept_imported_on_an_earlier_day() {
    let t = test_database();
    import(&t, &day_file("2026-12-26", vec![a_concept("lock-file")], vec![]));

    import(
        &t,
        &day_file("2026-12-27", vec![], vec![mention("lock-file", "s2", "/split", 3)]),
    );

    let sightings = SqliteSightingRepository::new(t.db.clone())
        .list_by_concept("lock-file")
        .unwrap();
    assert_eq!(sightings.iter().map(|it| it.count).collect::<Vec<_>>(), vec![1, 3]);
}

#[test]
fn importing_the_same_file_twice_leaves_the_database_unchanged() {
    let t = test_database();
    let file = day_file(
        "2026-12-26",
        vec![asked_after("lock-file", "npm-ci"), a_concept("npm-ci")],
        vec![mention("lock-file", "s1", "/split", 4)],
    );
    import(&t, &file);
    let before = dump(&t);

    import(&t, &file);

    assert_eq!(dump(&t), before);
}

#[test]
fn importing_an_older_day_again_leaves_the_database_unchanged() {
    let t = test_database();
    let first = day_file("2026-12-26", vec![a_concept("lock-file")], vec![]);
    let mut reworded = a_concept("lock-file");
    reworded["definition"] = json!("Other words.");
    reworded["difficulty"] = json!(3);
    import(&t, &first);
    import(&t, &day_file("2026-12-27", vec![reworded], vec![]));
    let before = dump(&t);

    import(&t, &first);

    assert_eq!(dump(&t), before);
}

#[test]
fn a_later_day_keeps_the_first_wording_and_raises_the_difficulty_to_the_hardest_day() {
    let t = test_database();
    import(&t, &day_file("2026-12-26", vec![a_concept("lock-file")], vec![]));
    let mut later = a_concept("lock-file");
    later["definition"] = json!("Other words.");
    later["difficulty"] = json!(3);

    import(&t, &day_file("2026-12-27", vec![later], vec![]));

    let concept = SqliteConceptRepository::new(t.db.clone())
        .find("lock-file")
        .unwrap()
        .unwrap();
    assert_eq!(concept.definition, "What lock-file means.");
    assert_eq!(concept.difficulty, 3);
    assert_eq!(concept.created_day, date!(2026 - 12 - 26));
}

#[test]
fn a_decision_and_its_cards_survive_a_re_import() {
    for status in [ConceptStatus::Kept, ConceptStatus::Skipped, ConceptStatus::Known] {
        let t = test_database();
        let file = day_file("2026-12-26", vec![a_concept("lock-file")], vec![]);
        let concepts = SqliteConceptRepository::new(t.db.clone());
        import(&t, &file);
        concepts.set_status("lock-file", status).unwrap();
        add_card(&t, "lock-file", 2);
        let before = dump(&t);

        import(&t, &file);

        assert_eq!(concepts.find("lock-file").unwrap().unwrap().status, status);
        assert_eq!(dump(&t), before);
    }
}

#[test]
fn a_file_naming_an_unknown_concept_is_refused_whole() {
    let t = test_database();
    let edge = day_file("2026-12-26", vec![asked_after("lock-file", "npm-ci")], vec![]);
    let mention = day_file(
        "2026-12-26",
        vec![a_concept("lock-file")],
        vec![mention("npm-ci", "s1", "/split", 4)],
    );

    for file in [edge, mention] {
        assert_eq!(rejection(&t, &file), "unknown concept: npm-ci");
        assert!(dump(&t).is_empty());
    }
}

#[test]
fn a_malformed_slug_is_refused() {
    let t = test_database();
    for slug in [
        "Lock-File",
        "lock file",
        "lock_file",
        "-lock",
        "lock-",
        "lock--file",
        "é",
        "",
    ] {
        let file = day_file("2026-12-26", vec![a_concept(slug)], vec![]);

        assert_eq!(rejection(&t, &file), format!("not a slug: {slug:?}"));
    }
    assert!(dump(&t).is_empty());
}

#[test]
fn a_malformed_file_is_refused() {
    let t = test_database();
    let bad_day = day_file("26.12.2026", vec![], vec![]);
    let mut bad_kind = asked_after("lock-file", "lock-file");
    bad_kind["edges"][0]["kind"] = json!("related_to");
    let bad_kind = day_file("2026-12-26", vec![bad_kind], vec![]);

    assert!(rejection(&t, &bad_day).contains("26.12.2026"));
    assert!(rejection(&t, &bad_kind).contains("related_to"));
    assert!(rejection(&t, r#"{"day":"2026-12-26","concepts":[]}"#).contains("mentions"));
    assert!(dump(&t).is_empty());
}
