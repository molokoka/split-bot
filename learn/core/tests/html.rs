use learn_core::html::{
    Candidate, Card, Decision, Neighbour, Neighbourhood, RankRow, render_candidate, render_card, render_neighbourhood,
    render_rank, render_reviewed_card,
};
use learn_core::schedule::Grade;
use time::macros::date;

fn lock_file() -> Candidate {
    Candidate {
        term: "lock file".into(),
        definition: "Records exact versions.".into(),
        example: "package-lock.json pins zod.".into(),
        decision: None,
    }
}

fn rank_row(term: &str) -> RankRow {
    RankRow {
        term: term.into(),
        usage: 12,
        connections: 3,
        familiarity: 0.25,
        priority: 9.0,
    }
}

#[test]
fn a_concept_shows_its_term_definition_and_example() {
    assert_eq!(
        render_candidate(&lock_file()),
        "<h3>lock file</h3>\n<p>Records exact versions.</p>\n<p><i>package-lock.json pins zod.</i></p>"
    );
}

#[test]
fn a_concept_without_an_example_has_no_example_line() {
    for example in ["", " ", "\n"] {
        let html = render_candidate(&Candidate {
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
    for (decision, heading) in [
        (Decision::Kept, "<h3>lock file — kept</h3>"),
        (Decision::Skipped, "<h3>lock file — skipped</h3>"),
        (Decision::Known, "<h3>lock file — known</h3>"),
    ] {
        let html = render_candidate(&Candidate {
            decision: Some(decision),
            ..lock_file()
        });

        assert_eq!(html.lines().next(), Some(heading));
    }
}

#[test]
fn a_card_shows_the_question_and_hides_the_answer_in_a_spoiler() {
    let card = Card {
        front: "What is a lock file?".into(),
        back: "Records exact versions.".into(),
    };

    assert_eq!(
        render_card(&card),
        "<p><b>What is a lock file?</b></p>\n<p><tg-spoiler>Records exact versions.</tg-spoiler></p>"
    );
}

#[test]
fn a_reviewed_card_shows_the_grade_and_the_next_day_under_the_answer() {
    let card = Card {
        front: "What is a lock file?".into(),
        back: "Records exact versions.".into(),
    };
    let result_of = |grade| {
        let html = render_reviewed_card(&card, grade, date!(2026 - 12 - 31));
        html.strip_prefix(&render_card(&card)).unwrap().to_string()
    };

    assert_eq!(result_of(Grade::Again), "\n<p>Again · next review 2026-12-31</p>");
    assert_eq!(result_of(Grade::Good), "\n<p>Good · next review 2026-12-31</p>");
    assert_eq!(result_of(Grade::Easy), "\n<p>Easy · next review 2026-12-31</p>");
}

#[test]
fn the_answer_is_only_ever_inside_the_spoiler() {
    let answer = "Records exact versions.";
    let card = Card {
        front: "What is a lock file?".into(),
        back: answer.into(),
    };
    let reviewed =
        [Grade::Again, Grade::Good, Grade::Easy].map(|grade| render_reviewed_card(&card, grade, date!(2026 - 12 - 31)));

    for html in std::iter::once(render_card(&card)).chain(reviewed) {
        let (before, rest) = html.split_once("<tg-spoiler>").unwrap();
        let (hidden, after) = rest.split_once("</tg-spoiler>").unwrap();
        assert_eq!(hidden, answer);
        assert!(!before.contains(answer) && !after.contains(answer), "{html}");
    }
}

#[test]
fn line_breaks_inside_a_text_are_kept() {
    let card = Card {
        front: "Difference?".into(),
        back: "type: alias\r\ninterface: shape\n".into(),
    };

    assert!(render_card(&card).ends_with("<tg-spoiler>type: alias<br>interface: shape</tg-spoiler></p>"));

    let concept = Candidate {
        definition: "Pins versions.\nAlso hashes.".into(),
        example: "npm ci\r\npnpm install".into(),
        ..lock_file()
    };

    assert!(
        render_candidate(&concept)
            .ends_with("<p>Pins versions.<br>Also hashes.</p>\n<p><i>npm ci<br>pnpm install</i></p>")
    );
}

#[test]
fn the_rank_table_has_a_row_per_concept_in_the_given_order() {
    assert_eq!(
        render_rank(&[rank_row("lock file"), rank_row("npm ci")]),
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
fn a_terms_neighbours_show_how_they_are_linked_and_how_well_they_are_known() {
    let html = render_neighbourhood(&Neighbourhood {
        term: "lock file".into(),
        neighbours: vec![Neighbour {
            term: "npm ci".into(),
            relation: "asked after".into(),
            familiarity: 1.0,
        }],
    });

    assert_eq!(
        html,
        "<h3>lock file</h3>\n\
         <table bordered striped><tr><th>Term</th><th>Link</th><th>Known</th></tr>\n\
         <tr><td>npm ci</td><td>asked after</td><td align=\"right\">100%</td></tr></table>"
    );
}

#[test]
fn a_term_without_neighbours_says_so() {
    let html = render_neighbourhood(&Neighbourhood {
        term: "lock file".into(),
        neighbours: vec![],
    });

    assert_eq!(html, "<h3>lock file</h3>\n<p>No linked concepts yet.</p>");
}

#[test]
fn every_text_is_escaped() {
    let raw = "<b>&amp;";
    let messages = [
        render_candidate(&Candidate {
            term: raw.into(),
            definition: raw.into(),
            example: raw.into(),
            decision: None,
        }),
        render_card(&Card {
            front: raw.into(),
            back: raw.into(),
        }),
        render_rank(&[rank_row(raw)]),
        render_neighbourhood(&Neighbourhood {
            term: raw.into(),
            neighbours: vec![Neighbour {
                term: raw.into(),
                relation: raw.into(),
                familiarity: 0.0,
            }],
        }),
    ];

    let escaped = messages.map(|it| (it.matches("&lt;b&gt;&amp;amp;").count(), it.contains(raw)));
    assert_eq!(escaped, [(3, false), (2, false), (1, false), (3, false)]);
}
