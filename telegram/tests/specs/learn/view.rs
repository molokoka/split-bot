use learn_core::schedule::{Grade, Placement, Step};
use learn_graph::{Card, CardKind, Concept, ConceptStatus, RankedConcept};
use split_telegram::learn::view::{render_card, render_concept, render_rank, render_reviewed_card};
use time::macros::date;

fn lock_file() -> Concept {
    Concept {
        slug: "lock-file".into(),
        term: "lock file".into(),
        definition: "Records exact versions.".into(),
        example: "package-lock.json pins zod.".into(),
        difficulty: 1,
        status: ConceptStatus::Candidate,
        created_day: date!(2026 - 12 - 26),
    }
}

fn card(front: &str, back: &str) -> Card {
    Card {
        id: 1,
        concept: "lock-file".into(),
        concept_status: ConceptStatus::Kept,
        kind: CardKind::Recognition,
        front: front.into(),
        back: back.into(),
        placement: Placement {
            step: Step::FIRST,
            due_day: date!(2026 - 12 - 31),
        },
        created_day: date!(2026 - 12 - 26),
    }
}

fn ranked(term: &str) -> RankedConcept {
    RankedConcept {
        slug: "lock-file".into(),
        term: term.into(),
        status: ConceptStatus::Kept,
        usage: 12,
        projects: 1,
        days: 1,
        connections: 3,
        familiarity: 0.25,
        priority: 9.0,
    }
}

#[test]
fn a_concept_shows_its_term_definition_and_example() {
    assert_eq!(
        render_concept(&lock_file()),
        "<h3>lock file</h3>\n<p>Records exact versions.</p>\n<p><i>package-lock.json pins zod.</i></p>"
    );
}

#[test]
fn a_concept_without_an_example_has_no_example_line() {
    for example in ["", " ", "\n"] {
        let html = render_concept(&Concept {
            example: example.into(),
            ..lock_file()
        });

        assert_eq!(
            html, "<h3>lock file</h3>\n<p>Records exact versions.</p>",
            "{example:?}"
        );
    }
}

#[test]
fn a_decided_concept_shows_the_decision_in_its_heading() {
    for (status, heading) in [
        (ConceptStatus::Kept, "<h3>lock file — kept</h3>"),
        (ConceptStatus::Skipped, "<h3>lock file — skipped</h3>"),
        (ConceptStatus::Known, "<h3>lock file — known</h3>"),
    ] {
        let html = render_concept(&Concept { status, ..lock_file() });

        assert_eq!(html.lines().next(), Some(heading));
    }
}

#[test]
fn a_card_shows_the_question_and_hides_the_answer_in_a_spoiler() {
    let card = card("What is a lock file?", "Records exact versions.");

    assert_eq!(
        render_card(&card),
        "<p><b>What is a lock file?</b></p>\n<p><tg-spoiler>Records exact versions.</tg-spoiler></p>"
    );
}

#[test]
fn a_reviewed_card_shows_the_grade_and_the_next_day_under_the_answer() {
    let card = card("What is a lock file?", "Records exact versions.");
    let result_of = |grade| {
        let html = render_reviewed_card(&card, grade);
        html.strip_prefix(&render_card(&card)).unwrap().to_string()
    };

    assert_eq!(result_of(Grade::Again), "\n<p>Again · next review 2026-12-31</p>");
    assert_eq!(result_of(Grade::Good), "\n<p>Good · next review 2026-12-31</p>");
    assert_eq!(result_of(Grade::Easy), "\n<p>Easy · next review 2026-12-31</p>");
}

#[test]
fn the_answer_is_only_ever_inside_the_spoiler() {
    let answer = "Records exact versions.";
    let card = card("What is a lock file?", answer);
    let reviewed = [Grade::Again, Grade::Good, Grade::Easy].map(|grade| render_reviewed_card(&card, grade));

    for html in std::iter::once(render_card(&card)).chain(reviewed) {
        let (before, rest) = html.split_once("<tg-spoiler>").unwrap();
        let (hidden, after) = rest.split_once("</tg-spoiler>").unwrap();
        assert_eq!(hidden, answer);
        assert!(!before.contains(answer) && !after.contains(answer), "{html}");
    }
}

#[test]
fn line_breaks_inside_a_text_are_kept() {
    let card = card("Difference?", "type: alias\r\ninterface: shape\n");

    assert!(render_card(&card).ends_with("<tg-spoiler>type: alias<br>interface: shape</tg-spoiler></p>"));

    let concept = Concept {
        definition: "Pins versions.\nAlso hashes.".into(),
        example: "npm ci\r\npnpm install".into(),
        ..lock_file()
    };

    assert!(
        render_concept(&concept)
            .ends_with("<p>Pins versions.<br>Also hashes.</p>\n<p><i>npm ci<br>pnpm install</i></p>")
    );
}

#[test]
fn the_rank_table_has_a_row_per_concept_in_the_given_order() {
    assert_eq!(
        render_rank(&[ranked("lock file"), ranked("npm ci")]),
        "<table bordered striped><tr><th>Term</th><th>Usage</th><th>Links</th><th>Known</th><th>Priority</th></tr>\n\
         <tr><td>lock file</td><td align=\"right\">12</td><td align=\"right\">3</td>\
         <td align=\"right\">25%</td><td align=\"right\">9.00</td></tr>\n\
         <tr><td>npm ci</td><td align=\"right\">12</td><td align=\"right\">3</td>\
         <td align=\"right\">25%</td><td align=\"right\">9.00</td></tr></table>"
    );
}

#[test]
fn an_empty_rank_says_so() {
    assert_eq!(render_rank(&[]), "<p>No concepts yet.</p>");
}

#[test]
fn every_text_is_escaped() {
    let raw = "<b>&amp;";
    let messages = [
        render_concept(&Concept {
            term: raw.into(),
            definition: raw.into(),
            example: raw.into(),
            ..lock_file()
        }),
        render_card(&card(raw, raw)),
        render_rank(&[ranked(raw)]),
    ];

    let escaped = messages.map(|it| (it.matches("&lt;b&gt;&amp;amp;").count(), it.contains(raw)));
    assert_eq!(escaped, [(3, false), (2, false), (1, false)]);
}
