use std::fmt::Display;

use learn_core::schedule::Grade;
use learn_graph::{Card, Concept, ConceptStatus, RankedConcept};

const LONGEST_TEXT: usize = 1000;

pub fn render_concept(concept: &Concept) -> String {
    let decision = match concept.status {
        ConceptStatus::Candidate => "",
        ConceptStatus::Kept => " — kept",
        ConceptStatus::Skipped => " — skipped",
        ConceptStatus::Known => " — known",
    };
    let mut lines = vec![
        format!("<h3>{}{decision}</h3>", escaped(&concept.term)),
        format!("<p>{}</p>", escaped(&shortened(&concept.definition))),
    ];
    let example = shortened(&concept.example);
    if !example.trim().is_empty() {
        lines.push(format!("<p><i>{}</i></p>", escaped(&example)));
    }
    lines.join("\n")
}

pub fn render_card(card: &Card) -> String {
    format!(
        "<p><b>{}</b></p>\n<p><tg-spoiler>{}</tg-spoiler></p>",
        escaped(&card.front),
        escaped(&shortened_answer(&card.back))
    )
}

pub fn render_reviewed_card(card: &Card, grade: Grade) -> String {
    format!(
        "{}\n<p>{} · next review {}</p>",
        render_card(card),
        grade_label(grade),
        card.placement.due_day
    )
}

pub fn grade_label(grade: Grade) -> &'static str {
    match grade {
        Grade::Again => "Again",
        Grade::Good => "Good",
        Grade::Easy => "Easy",
    }
}

pub fn render_rank(concepts: &[RankedConcept]) -> String {
    if concepts.is_empty() {
        return "<p>No concepts yet.</p>".to_string();
    }
    let header: String = ["Term", "Usage", "Links", "Known", "Priority"]
        .map(|it| format!("<th>{it}</th>"))
        .concat();
    let rows = concepts.iter().map(|it| {
        [
            format!("<td>{}</td>", escaped(&it.term)),
            number_cell(it.usage),
            number_cell(it.connections),
            number_cell(format!("{:.0}%", it.familiarity * 100.0)),
            number_cell(format!("{:.2}", it.priority)),
        ]
        .concat()
    });
    let rows: Vec<String> = std::iter::once(header)
        .chain(rows)
        .map(|cells| format!("<tr>{cells}</tr>"))
        .collect();
    format!("<table bordered striped>{}</table>", rows.join("\n"))
}

fn number_cell(value: impl Display) -> String {
    format!("<td align=\"right\">{value}</td>")
}

fn shortened_answer(back: &str) -> String {
    match back.split_once('\n') {
        Some((definition, example)) => format!("{}\n{}", shortened(definition), shortened(example)),
        None => shortened(back),
    }
}

fn shortened(text: &str) -> String {
    if text.chars().count() <= LONGEST_TEXT {
        return text.to_string();
    }
    text.chars().take(LONGEST_TEXT - 1).chain(['…']).collect()
}

fn escaped(text: &str) -> String {
    text.trim()
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace("\r\n", "<br>")
        .replace('\n', "<br>")
}
