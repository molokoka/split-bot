use std::path::Path;

use learn_core::contracts::TermList;
use learn_distiller::{LanguageModel, ModelError, distill};
use learn_graph::import_day;
use learn_miner::mine;
use time::macros::date;

use crate::support::{World, transcript};

const ONE_QUESTION: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/one-question");

struct RecordedClaude;

impl LanguageModel for RecordedClaude {
    fn complete(&self, _prompt: &str) -> Result<String, ModelError> {
        Ok(std::fs::read_to_string(format!("{ONE_QUESTION}/claude-answer.json"))?)
    }
}

fn the_evenings_question_is_learned_from(w: &World) {
    let sessions = format!("{ONE_QUESTION}/sessions");
    let mining = mine(Path::new(&sessions), date!(2026 - 12 - 27), &[]).unwrap();
    let distilled = distill(&mining.mined_day, &TermList::default(), &RecordedClaude).unwrap();
    import_day(&w.db, &distilled).unwrap();
}

#[test]
fn a_question_from_a_session_becomes_a_concept_then_a_card_then_knowledge() {
    let w = World::new();
    w.set_time("2026-12-27T23:00:00Z");
    the_evenings_question_is_learned_from(&w);

    w.poll_at("2026-12-28T07:00:00Z");
    assert_eq!(
        w.readable_chat(),
        transcript(&[
            "#1 bot:",
            "     # lock file",
            "     A file that records the exact version of every installed package.",
            "     package-lock.json pins zod to one version.",
            "     [Keep] [Skip] [Know it]",
        ])
    );

    w.owner_taps_on("lock file", "Keep");
    w.poll_at("2026-12-29T07:00:00Z");
    assert_eq!(
        w.readable_chat(),
        transcript(&[
            "#1 bot:",
            "     # lock file — kept",
            "     A file that records the exact version of every installed package.",
            "     package-lock.json pins zod to one version.",
            "     [✓ Keep] [Skip] [Know it]",
            "[alice] taps [Keep] on #1",
            "#2 bot:",
            "     What is “lock file”?",
            "     (hidden: A file that records the exact version of every installed package.",
            "     package-lock.json pins zod to one version.)",
            "     [Again] [Good] [Easy]",
        ])
    );

    w.owner_taps_on("lock file", "Good");
    w.owner_says("/rank");
    assert_eq!(
        w.readable_chat(),
        transcript(&[
            "#1 bot:",
            "     # lock file — kept",
            "     A file that records the exact version of every installed package.",
            "     package-lock.json pins zod to one version.",
            "     [✓ Keep] [Skip] [Know it]",
            "[alice] taps [Keep] on #1",
            "#2 bot:",
            "     What is “lock file”?",
            "     (hidden: A file that records the exact version of every installed package.",
            "     package-lock.json pins zod to one version.)",
            "     Good · next review 2027-01-01",
            "[alice] taps [Good] on #2",
            "[alice] /rank",
            "#3 bot:",
            "     | Term      | Usage | Links | Known | Priority |",
            "     | lock file | 1     | 0     | 25%   | 0.75     |",
        ])
    );
}
