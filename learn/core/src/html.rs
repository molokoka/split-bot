use time::Date;

use crate::schedule::Grade;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    Kept,
    Skipped,
    Known,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candidate {
    pub term: String,
    pub definition: String,
    pub example: String,
    pub decision: Option<Decision>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Card {
    pub front: String,
    pub back: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RankRow {
    pub term: String,
    pub usage: i64,
    pub connections: i64,
    pub familiarity: f64,
    pub priority: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Neighbour {
    pub term: String,
    pub relation: String,
    pub familiarity: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Neighbourhood {
    pub term: String,
    pub neighbours: Vec<Neighbour>,
}

pub fn render_candidate(candidate: &Candidate) -> String {
    let decision = match candidate.decision {
        None => "",
        Some(Decision::Kept) => " — kept",
        Some(Decision::Skipped) => " — skipped",
        Some(Decision::Known) => " — known",
    };
    let mut lines = vec![
        format!("<h3>{}{decision}</h3>", escaped(&candidate.term)),
        format!("<p>{}</p>", escaped(&candidate.definition)),
    ];
    if !candidate.example.trim().is_empty() {
        lines.push(format!("<p><i>{}</i></p>", escaped(&candidate.example)));
    }
    lines.join("\n")
}

pub fn render_card(card: &Card) -> String {
    format!(
        "<p><b>{}</b></p>\n<p><tg-spoiler>{}</tg-spoiler></p>",
        escaped(&card.front),
        escaped(&card.back)
    )
}

pub fn render_reviewed_card(card: &Card, grade: Grade, next_day: Date) -> String {
    let grade = match grade {
        Grade::Again => "Again",
        Grade::Good => "Good",
        Grade::Easy => "Easy",
    };
    format!("{}\n<p>{grade} · next review {next_day}</p>", render_card(card))
}

pub fn render_rank(rows: &[RankRow]) -> String {
    if rows.is_empty() {
        return "<p>No concepts yet.</p>".to_string();
    }
    let rows = rows.iter().map(|it| {
        [
            text_cell(&it.term),
            number_cell(it.usage),
            number_cell(it.connections),
            number_cell(percent(it.familiarity)),
            number_cell(format!("{:.2}", it.priority)),
        ]
        .concat()
    });
    table(&["Term", "Usage", "Links", "Known", "Priority"], rows)
}

pub fn render_neighbourhood(neighbourhood: &Neighbourhood) -> String {
    let body = if neighbourhood.neighbours.is_empty() {
        "<p>No linked concepts yet.</p>".to_string()
    } else {
        let rows = neighbourhood.neighbours.iter().map(|it| {
            [
                text_cell(&it.term),
                text_cell(&it.relation),
                number_cell(percent(it.familiarity)),
            ]
            .concat()
        });
        table(&["Term", "Link", "Known"], rows)
    };
    format!("<h3>{}</h3>\n{body}", escaped(&neighbourhood.term))
}

fn table(headers: &[&str], rows: impl Iterator<Item = String>) -> String {
    let header: String = headers.iter().map(|it| format!("<th>{it}</th>")).collect();
    let rows: Vec<String> = std::iter::once(header)
        .chain(rows)
        .map(|cells| format!("<tr>{cells}</tr>"))
        .collect();
    format!("<table bordered striped>{}</table>", rows.join("\n"))
}

fn text_cell(text: &str) -> String {
    format!("<td>{}</td>", escaped(text))
}

fn number_cell(value: impl std::fmt::Display) -> String {
    format!("<td align=\"right\">{value}</td>")
}

fn percent(share: f64) -> String {
    format!("{:.0}%", share * 100.0)
}

fn escaped(text: &str) -> String {
    text.trim()
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace("\r\n", "<br>")
        .replace('\n', "<br>")
}
