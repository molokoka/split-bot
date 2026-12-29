#![allow(dead_code)]

use std::path::PathBuf;
use std::rc::Rc;

use learn_core::schedule::{Placement, Step};
use learn_graph::{
    Card, CardKind, CardRepository, ConceptRepository, ConceptStatus, NewCard, SqliteCardRepository,
    SqliteConceptRepository, import_day, read_distilled_day,
};
use rusqlite::Connection;
use rusqlite::types::Value;
use serde_json::json;
use split_storage::connect_database;
use time::Date;
use time::macros::date;

pub struct TestDatabase {
    pub db: Rc<Connection>,
    pub path: PathBuf,
    _dir: tempfile::TempDir,
}

pub fn test_database() -> TestDatabase {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("learn-test.db");
    let db = connect_database(path.to_str().unwrap()).unwrap();
    TestDatabase { db, path, _dir: dir }
}

pub fn day_file(day: &str, concepts: Vec<serde_json::Value>, mentions: Vec<serde_json::Value>) -> String {
    json!({ "day": day, "concepts": concepts, "mentions": mentions }).to_string()
}

pub fn a_concept(slug: &str) -> serde_json::Value {
    json!({
        "slug": slug,
        "term": slug.replace('-', " "),
        "definition": format!("What {slug} means."),
        "example": format!("Where {slug} shows up."),
        "difficulty": 1,
        "sightings": [sighting("s1", "/split")],
        "edges": []
    })
}

pub fn asked_after(slug: &str, target: &str) -> serde_json::Value {
    let mut concept = a_concept(slug);
    concept["edges"] = json!([{ "kind": "asked_after", "target": target }]);
    concept
}

pub fn sighting(session: &str, project: &str) -> serde_json::Value {
    json!({ "session_id": session, "project": project, "asked_at": "2026-12-26T18:30:52Z" })
}

pub fn mention(slug: &str, session: &str, project: &str, count: i64) -> serde_json::Value {
    json!({ "slug": slug, "session_id": session, "project": project, "count": count })
}

pub fn import(t: &TestDatabase, file: &str) {
    import_day(&t.db, &read_distilled_day(file).unwrap()).unwrap();
}

pub fn add_card(t: &TestDatabase, slug: &str, step: i64) {
    t.db.execute(
        "INSERT INTO card (concept, kind, front, back, step, due_day, created_day) \
         VALUES (?, 'recognition', 'front', 'back', ?, '2026-12-27', '2026-12-26')",
        (slug, step),
    )
    .unwrap();
}

pub const STATUSES_NOT_KEPT: [ConceptStatus; 3] =
    [ConceptStatus::Candidate, ConceptStatus::Skipped, ConceptStatus::Known];

pub fn cards(t: &TestDatabase) -> SqliteCardRepository {
    SqliteCardRepository::new(t.db.clone())
}

pub fn set_status(t: &TestDatabase, slug: &str, status: ConceptStatus) {
    SqliteConceptRepository::new(t.db.clone())
        .set_status(slug, status)
        .unwrap();
}

pub fn kept_concepts(slugs: &[&str]) -> TestDatabase {
    let t = test_database();
    let concepts = slugs.iter().map(|it| a_concept(it)).collect();
    import(&t, &day_file("2026-12-26", concepts, vec![]));
    for slug in slugs {
        set_status(&t, slug, ConceptStatus::Kept);
    }
    t
}

pub fn a_new_card(slug: &str, step: u8, due_day: Date) -> NewCard {
    NewCard {
        concept: slug.into(),
        kind: CardKind::Recognition,
        front: format!("What is {slug}?"),
        back: format!("What {slug} means."),
        placement: Placement {
            step: Step::from_index(step).unwrap(),
            due_day,
        },
        created_day: date!(2026 - 12 - 01),
    }
}

pub fn stored_card(t: &TestDatabase, id: i64) -> Card {
    cards(t).find(id).unwrap().unwrap()
}

pub fn dump(t: &TestDatabase) -> Vec<Vec<Value>> {
    ["concept", "edge", "sighting", "card", "review"]
        .into_iter()
        .flat_map(|table| {
            let mut statement = t.db.prepare(&format!("SELECT * FROM {table} ORDER BY rowid")).unwrap();
            let columns = statement.column_count();
            statement
                .query_map([], |r| (0..columns).map(|i| r.get(i)).collect())
                .unwrap()
                .collect::<Result<Vec<Vec<Value>>, _>>()
                .unwrap()
        })
        .collect()
}
