mod common;

use common::*;
use learn_core::contracts::{EdgeKind, TermList};
use learn_distiller::{LanguageModel, ModelError, distill};
use learn_graph::{
    ConceptRepository, EdgeDirection, EdgeRepository, Neighbour, SightingKind, SightingRepository,
    SqliteConceptRepository, SqliteEdgeRepository, SqliteSightingRepository,
};
use learn_miner::mine;
use serde_json::{Value, json};
use time::macros::date;

struct RecordedModel(Value);

impl LanguageModel for RecordedModel {
    fn complete(&self, _prompt: &str) -> Result<String, ModelError> {
        Ok(self.0.to_string())
    }
}

fn line(kind: &str, uuid: &str, text: &str) -> String {
    json!({
        "type": kind,
        "uuid": uuid,
        "sessionId": "s1",
        "cwd": "/split",
        "timestamp": "2026-12-26T18:30:52.104Z",
        "promptSource": "typed",
        "message": { "content": text }
    })
    .to_string()
}

fn described(slug: &str, term: &str) -> Value {
    json!({ "slug": slug, "term": term, "definition": "Definition.", "example": "Example." })
}

#[test]
fn each_crate_reads_what_the_one_before_it_wrote() {
    let t = test_database();
    import(&t, &day_file("2026-12-25", vec![a_concept("npm-ci")], vec![]));
    let printed_terms = serde_json::to_string(&TermList {
        terms: SqliteConceptRepository::new(t.db.clone()).terms().unwrap(),
    })
    .unwrap();
    let known: TermList = serde_json::from_str(&printed_terms).unwrap();
    let projects = tempfile::tempdir().unwrap();
    std::fs::create_dir(projects.path().join("-split")).unwrap();
    std::fs::write(
        projects.path().join("-split/s1.jsonl"),
        [
            line("user", "u1", "what is npm ci?"),
            line("assistant", "a1", "It installs what the lock file says."),
            line("user", "u2", "what is a lock file?"),
        ]
        .join("\n"),
    )
    .unwrap();

    let mining = mine(projects.path(), date!(2026 - 12 - 26), &known.terms).unwrap();
    let mined = serde_json::to_string(&mining.mined_day).unwrap();
    let model = RecordedModel(json!({
        "concepts": [described("npm-clean-install", "npm ci"), described("lock-file", "lock file")],
        "exchanges": [{ "id": 0, "slug": "npm-clean-install" }, { "id": 1, "slug": "lock-file" }]
    }));
    let distilled = distill(&serde_json::from_str(&mined).unwrap(), &known, &model).unwrap();
    import(&t, &serde_json::to_string(&distilled).unwrap());

    assert_eq!(
        SqliteEdgeRepository::new(t.db.clone()).neighbours("lock-file").unwrap(),
        vec![Neighbour {
            slug: "npm-ci".into(),
            term: "npm ci".into(),
            kind: EdgeKind::AskedAfter,
            direction: EdgeDirection::Outgoing,
        }]
    );
    let sightings: Vec<_> = SqliteSightingRepository::new(t.db.clone())
        .list_by_concept("npm-ci")
        .unwrap()
        .into_iter()
        .map(|it| (it.day, it.kind, it.count))
        .collect();
    assert_eq!(
        sightings,
        [
            (date!(2026 - 12 - 25), SightingKind::Asked, 1),
            (date!(2026 - 12 - 26), SightingKind::Asked, 1),
            (date!(2026 - 12 - 26), SightingKind::Mentioned, 1),
        ]
    );
}
