use learn_core::schedule::{Placement, Step};
use learn_graph::{CardKind, CardRepository, ConceptStatus, NewCard, SqliteCardRepository};
use time::Date;
use time::macros::date;

use super::world::World;

pub const TODAY: Date = date!(2026 - 12 - 28);
pub const LONG_AGO: Date = date!(2026 - 11 - 01);
pub const BUTTONS: &str = "[Again] [Good] [Easy]";
pub const NOTHING_DUE: &str = "Nothing to review today.";

impl World {
    pub fn keep(&self, concepts: &[(&str, u32)]) {
        self.import(concepts);
        for (slug, _) in concepts {
            self.decide(slug, ConceptStatus::Kept);
        }
    }

    pub fn add_card(&self, slug: &str, step: u8, due_day: Date, created_day: Date) {
        self.keep(&[(slug, 1)]);
        SqliteCardRepository::new(self.db.clone())
            .add(&NewCard {
                concept: slug.into(),
                kind: CardKind::Recognition,
                front: question(slug),
                back: format!("What {slug} means.\nWhere {slug} shows up."),
                placement: Placement {
                    step: Step::from_index(step).unwrap(),
                    due_day,
                },
                created_day,
            })
            .unwrap();
    }

    pub fn questions_in_chat(&self) -> Vec<String> {
        self.chat()
            .split("<b>")
            .skip(1)
            .map(|it| it.split("</b>").next().unwrap().to_string())
            .collect()
    }
}

fn question(slug: &str) -> String {
    format!("What is “{}”?", slug.replace('-', " "))
}

pub fn with_card_due_today() -> World {
    let w = World::new();
    w.add_card("lock-file", 0, TODAY, LONG_AGO);
    w
}

pub fn with_three_due_cards() -> World {
    let w = World::new();
    for slug in ["lock-file", "npm-ci", "zod"] {
        w.add_card(slug, 0, TODAY, LONG_AGO);
    }
    w
}

pub fn plain_card(message_id: i64, slug: &str) -> String {
    [
        format!("#{message_id} bot:"),
        format!("     <p><b>{}</b></p>", question(slug)),
        format!("     <p><tg-spoiler>What {slug} means.<br>Where {slug} shows up.</tg-spoiler></p>"),
    ]
    .join("\n")
}

pub fn open_card(message_id: i64, slug: &str) -> String {
    format!("{}\n     {BUTTONS}", plain_card(message_id, slug))
}

pub fn graded_card(message_id: i64, slug: &str, grade: &str, next_day: &str) -> String {
    format!(
        "{}\n     <p>{grade} · next review {next_day}</p>",
        plain_card(message_id, slug)
    )
}

pub fn transcript(entries: &[&str]) -> String {
    entries.join("\n")
}

pub fn questions(slugs: &[&str]) -> Vec<String> {
    slugs.iter().map(|it| question(it)).collect()
}
