use std::cell::RefCell;

use learn_distiller::{
    AskedExchange, DistillError, EdgeKind, KnownTerm, KnownTerms, LanguageModel, Mention, MinedDay, ModelError, distill,
};
use serde_json::{Value, json};

struct RecordedModel {
    response: String,
    prompts: RefCell<Vec<String>>,
}

impl RecordedModel {
    fn answering(response: impl ToString) -> Self {
        Self {
            response: response.to_string(),
            prompts: RefCell::new(Vec::new()),
        }
    }
}

impl LanguageModel for RecordedModel {
    fn complete(&self, prompt: &str) -> Result<String, ModelError> {
        self.prompts.borrow_mut().push(prompt.to_string());
        Ok(self.response.clone())
    }
}

struct UnreachableModel;

impl LanguageModel for UnreachableModel {
    fn complete(&self, _prompt: &str) -> Result<String, ModelError> {
        panic!("the model must not be called")
    }
}

fn asked(session_id: &str, position: u32, question: &str) -> AskedExchange {
    AskedExchange {
        session_id: session_id.into(),
        project: format!("/work/{session_id}"),
        position,
        asked_at: format!("2026-12-26T18:{position:02}:00Z"),
        question: question.into(),
        answer: format!("Answer to {question}"),
    }
}

fn mined(exchanges: Vec<AskedExchange>) -> MinedDay {
    MinedDay {
        day: "2026-12-26".into(),
        exchanges,
        mentions: vec![],
    }
}

fn known(terms: &[(&str, &str)]) -> KnownTerms {
    KnownTerms {
        terms: terms
            .iter()
            .map(|(slug, term)| KnownTerm {
                slug: slug.to_string(),
                term: term.to_string(),
            })
            .collect(),
    }
}

fn concept(slug: &str, term: &str) -> Value {
    json!({
        "slug": slug,
        "term": term,
        "definition": format!("Definition of {term}."),
        "example": format!("Example of {term}."),
    })
}

fn response(concepts: Vec<Value>, slugs: &[Option<&str>]) -> Value {
    let exchanges: Vec<Value> = slugs
        .iter()
        .enumerate()
        .map(|(id, slug)| json!({ "id": id, "slug": slug }))
        .collect();
    json!({ "concepts": concepts, "exchanges": exchanges })
}

fn edges_of<'a>(day: &'a learn_distiller::DistilledDay, slug: &str) -> Vec<(EdgeKind, &'a str)> {
    let concept = day.concepts.iter().find(|c| c.slug == slug).unwrap();
    concept.edges.iter().map(|e| (e.kind, e.target.as_str())).collect()
}

fn invalid_response_error(day: &MinedDay, response: impl ToString) -> (String, String) {
    let model = RecordedModel::answering(response);
    match distill(day, &KnownTerms::default(), &model).unwrap_err() {
        DistillError::InvalidResponse { reason, response } => (reason, response),
        other => panic!("expected an invalid response error, got {other:?}"),
    }
}

#[test]
fn a_question_becomes_a_concept_with_its_sighting() {
    let model = RecordedModel::answering(response(vec![concept("lock-file", "lock file")], &[Some("lock-file")]));

    let day = distill(
        &mined(vec![asked("s1", 3, "what is lock file ?")]),
        &KnownTerms::default(),
        &model,
    )
    .unwrap();

    assert_eq!(
        serde_json::to_value(&day).unwrap(),
        json!({
            "day": "2026-12-26",
            "concepts": [{
                "slug": "lock-file",
                "term": "lock file",
                "definition": "Definition of lock file.",
                "example": "Example of lock file.",
                "difficulty": 1,
                "sightings": [
                    { "session_id": "s1", "project": "/work/s1", "asked_at": "2026-12-26T18:03:00Z" }
                ],
                "edges": []
            }],
            "mentions": []
        })
    );
}

#[test]
fn several_questions_about_one_concept_merge_and_count_as_difficulty() {
    let model = RecordedModel::answering(response(
        vec![concept("lock-file", "lock file")],
        &[Some("lock-file"), Some("lock-file"), Some("lock-file")],
    ));
    let day = mined(vec![asked("s1", 0, "a?"), asked("s1", 1, "b?"), asked("s2", 0, "c?")]);

    let distilled = distill(&day, &KnownTerms::default(), &model).unwrap();

    assert_eq!(distilled.concepts.len(), 1);
    assert_eq!(distilled.concepts[0].difficulty, 3);
    let sessions: Vec<&str> = distilled.concepts[0]
        .sightings
        .iter()
        .map(|s| s.session_id.as_str())
        .collect();
    assert_eq!(sessions, ["s1", "s1", "s2"]);
    assert!(distilled.concepts[0].edges.is_empty());
}

#[test]
fn a_concept_listed_twice_in_the_response_merges_into_the_first() {
    let mut second = concept("lock-file", "lockfile");
    second["definition"] = json!("Another definition.");
    let model = RecordedModel::answering(response(
        vec![concept("lock-file", "lock file"), second],
        &[Some("lock-file"), Some("lock-file")],
    ));

    let day = distill(
        &mined(vec![asked("s1", 0, "a?"), asked("s1", 1, "b?")]),
        &KnownTerms::default(),
        &model,
    )
    .unwrap();

    assert_eq!(day.concepts.len(), 1);
    assert_eq!(day.concepts[0].definition, "Definition of lock file.");
    assert_eq!(day.concepts[0].difficulty, 2);
}

#[test]
fn an_exchange_points_at_the_concept_asked_right_before_it() {
    let model = RecordedModel::answering(response(
        vec![concept("npm-ci", "npm ci"), concept("lock-file", "lock file")],
        &[Some("npm-ci"), Some("lock-file")],
    ));

    let day = distill(
        &mined(vec![asked("s1", 0, "a?"), asked("s1", 1, "b?")]),
        &KnownTerms::default(),
        &model,
    )
    .unwrap();

    assert_eq!(edges_of(&day, "lock-file"), [(EdgeKind::AskedAfter, "npm-ci")]);
    assert_eq!(edges_of(&day, "npm-ci"), []);
    assert_eq!(
        serde_json::to_value(&day.concepts[1].edges).unwrap(),
        json!([{ "kind": "asked_after", "target": "npm-ci" }])
    );
}

#[test]
fn position_decides_the_order_not_the_place_in_the_file() {
    let model = RecordedModel::answering(response(
        vec![concept("lock-file", "lock file"), concept("npm-ci", "npm ci")],
        &[Some("lock-file"), Some("npm-ci")],
    ));

    let day = distill(
        &mined(vec![asked("s1", 1, "b?"), asked("s1", 0, "a?")]),
        &KnownTerms::default(),
        &model,
    )
    .unwrap();

    assert_eq!(edges_of(&day, "lock-file"), [(EdgeKind::AskedAfter, "npm-ci")]);
    assert_eq!(edges_of(&day, "npm-ci"), []);
}

#[test]
fn questions_in_different_sessions_are_not_linked() {
    let model = RecordedModel::answering(response(
        vec![concept("npm-ci", "npm ci"), concept("lock-file", "lock file")],
        &[Some("npm-ci"), Some("lock-file")],
    ));

    let day = distill(
        &mined(vec![asked("s1", 0, "a?"), asked("s2", 1, "b?")]),
        &KnownTerms::default(),
        &model,
    )
    .unwrap();

    assert_eq!(edges_of(&day, "lock-file"), []);
}

#[test]
fn the_same_pair_asked_twice_gives_one_edge() {
    let model = RecordedModel::answering(response(
        vec![concept("npm-ci", "npm ci"), concept("lock-file", "lock file")],
        &[Some("npm-ci"), Some("lock-file"), Some("npm-ci"), Some("lock-file")],
    ));
    let exchanges = (0..4).map(|position| asked("s1", position, "?")).collect();

    let day = distill(&mined(exchanges), &KnownTerms::default(), &model).unwrap();

    assert_eq!(edges_of(&day, "lock-file"), [(EdgeKind::AskedAfter, "npm-ci")]);
    assert_eq!(edges_of(&day, "npm-ci"), [(EdgeKind::AskedAfter, "lock-file")]);
}

#[test]
fn a_question_without_a_concept_is_left_out_and_breaks_the_chain() {
    let model = RecordedModel::answering(response(
        vec![concept("npm-ci", "npm ci"), concept("lock-file", "lock file")],
        &[Some("npm-ci"), None, Some("lock-file")],
    ));
    let exchanges = (0..3).map(|position| asked("s1", position, "?")).collect();

    let day = distill(&mined(exchanges), &KnownTerms::default(), &model).unwrap();

    assert_eq!(day.concepts.len(), 2);
    assert_eq!(edges_of(&day, "lock-file"), []);
}

#[test]
fn a_concept_named_like_a_known_term_reuses_its_slug() {
    let model = RecordedModel::answering(response(
        vec![concept("npm-ci", "npm ci"), concept("lockfile", "Lock-File")],
        &[Some("lockfile"), Some("npm-ci"), Some("lockfile")],
    ));
    let exchanges = (0..3).map(|position| asked("s1", position, "?")).collect();

    let day = distill(&mined(exchanges), &known(&[("lock-file", "lock file")]), &model).unwrap();

    let slugs: Vec<&str> = day.concepts.iter().map(|c| c.slug.as_str()).collect();
    assert_eq!(slugs, ["npm-ci", "lock-file"]);
    assert_eq!(edges_of(&day, "npm-ci"), [(EdgeKind::AskedAfter, "lock-file")]);
}

#[test]
fn terms_that_differ_only_in_symbols_stay_apart() {
    let model = RecordedModel::answering(response(vec![concept("c-sharp", "C#")], &[Some("c-sharp")]));

    let day = distill(
        &mined(vec![asked("s1", 0, "what is C#?")]),
        &known(&[("c-plus-plus", "C++")]),
        &model,
    )
    .unwrap();

    assert_eq!(day.concepts[0].slug, "c-sharp");
}

#[test]
fn mentions_are_copied_from_the_mined_day() {
    let model = RecordedModel::answering(response(vec![concept("npm-ci", "npm ci")], &[Some("npm-ci")]));
    let mut day = mined(vec![asked("s1", 0, "a?")]);
    day.mentions = vec![Mention {
        slug: "lock-file".into(),
        session_id: "s1".into(),
        project: "/work/s1".into(),
        count: 4,
    }];

    let distilled = distill(&day, &KnownTerms::default(), &model).unwrap();

    assert_eq!(distilled.mentions, day.mentions);
}

#[test]
fn a_day_without_questions_keeps_its_mentions_and_does_not_call_the_model() {
    let mut day = mined(vec![]);
    day.mentions = vec![Mention {
        slug: "lock-file".into(),
        session_id: "s1".into(),
        project: "/work/s1".into(),
        count: 4,
    }];

    let distilled = distill(&day, &KnownTerms::default(), &UnreachableModel).unwrap();

    assert_eq!(distilled.day, "2026-12-26");
    assert!(distilled.concepts.is_empty());
    assert_eq!(distilled.mentions, day.mentions);
}

#[test]
fn the_prompt_holds_the_exchanges_and_the_known_terms() {
    let model = RecordedModel::answering(response(vec![concept("lock-file", "lock file")], &[Some("lock-file")]));

    distill(
        &mined(vec![asked("s1", 0, "what is \"lock file\" ?")]),
        &known(&[("declare-module", "declare module")]),
        &model,
    )
    .unwrap();

    let prompts = model.prompts.borrow();
    assert_eq!(prompts.len(), 1);
    assert!(prompts[0].contains("JSON only"));
    assert!(prompts[0].contains(r#""question": "what is \"lock file\" ?""#));
    assert!(prompts[0].contains(r#""answer": "Answer to what is \"lock file\" ?""#));
    assert!(prompts[0].contains(r#""slug": "declare-module""#));
}

#[test]
fn a_response_in_a_code_fence_is_accepted() {
    let body = response(vec![concept("lock-file", "lock file")], &[Some("lock-file")]);
    let model = RecordedModel::answering(format!("```json\n{body}\n```\n"));

    let day = distill(&mined(vec![asked("s1", 0, "a?")]), &KnownTerms::default(), &model).unwrap();

    assert_eq!(day.concepts[0].slug, "lock-file");
}

#[test]
fn a_response_that_is_not_json_is_an_error_with_its_text() {
    let day = mined(vec![asked("s1", 0, "a?")]);

    let (_, text) = invalid_response_error(&day, "Sorry, I can't help with that.");

    assert_eq!(text, "Sorry, I can't help with that.");
    let shown = DistillError::InvalidResponse {
        reason: "reason".into(),
        response: text,
    };
    assert!(shown.to_string().contains("Sorry, I can't help with that."));
}

#[test]
fn a_response_missing_a_field_is_an_error_naming_the_field() {
    let day = mined(vec![asked("s1", 0, "a?")]);
    for field in ["slug", "term", "definition", "example"] {
        let mut incomplete = concept("lock-file", "lock file");
        incomplete.as_object_mut().unwrap().remove(field);

        let (reason, _) = invalid_response_error(&day, response(vec![incomplete], &[Some("lock-file")]));

        assert!(reason.contains(field), "{reason}");
    }
}

#[test]
fn an_exchange_answered_without_a_slug_field_is_an_error() {
    let day = mined(vec![asked("s1", 0, "a?")]);

    let (reason, _) = invalid_response_error(&day, json!({ "concepts": [], "exchanges": [{ "id": 0 }] }));

    assert!(reason.contains("slug"), "{reason}");
}

#[test]
fn a_blank_field_is_an_error() {
    let day = mined(vec![asked("s1", 0, "a?")]);
    for field in ["term", "definition", "example"] {
        let mut blank = concept("lock-file", "lock file");
        blank[field] = json!("  ");

        let (reason, _) = invalid_response_error(&day, response(vec![blank], &[Some("lock-file")]));

        assert!(reason.contains(field), "{reason}");
    }
}

#[test]
fn a_malformed_slug_is_an_error() {
    let day = mined(vec![asked("s1", 0, "a?")]);
    for slug in [
        "Lock-File",
        "lock file",
        "lock_file",
        "-lock",
        "lock-",
        "lock--file",
        "",
    ] {
        let (reason, _) = invalid_response_error(&day, response(vec![concept(slug, "lock file")], &[Some(slug)]));

        assert!(reason.contains(&format!("{slug:?}")), "{reason}");
    }
}

#[test]
fn a_response_that_does_not_match_the_exchanges_is_an_error() {
    let day = mined(vec![asked("s1", 0, "a?"), asked("s1", 1, "b?")]);
    let lock_file = || vec![concept("lock-file", "lock file")];
    let answers = |exchanges: Value| json!({ "concepts": lock_file(), "exchanges": exchanges });
    let cases = [
        (
            "exchange 1 is missing",
            answers(json!([{ "id": 0, "slug": "lock-file" }])),
        ),
        (
            "exchange 0 is answered twice",
            answers(json!([{ "id": 0, "slug": "lock-file" }, { "id": 0, "slug": null }, { "id": 1, "slug": null }])),
        ),
        (
            "exchange 2 does not exist",
            response(lock_file(), &[Some("lock-file"), None, None]),
        ),
        (
            "exchange 1 names the undefined concept \"npm-ci\"",
            response(lock_file(), &[Some("lock-file"), Some("npm-ci")]),
        ),
        (
            "concept \"lock-file\" has no exchange",
            response(lock_file(), &[None, None]),
        ),
    ];
    for (expected, answer) in cases {
        let (reason, _) = invalid_response_error(&day, answer);

        assert_eq!(reason, expected);
    }
}
