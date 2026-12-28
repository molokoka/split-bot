use learn_core::html::{
    Candidate, Card, Decision, Digest, Neighbour, Neighbourhood, RankRow, render_card, render_digest,
    render_neighbourhood, render_rank, render_reviewed_card,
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

fn digest(candidates: Vec<Candidate>) -> String {
    render_digest(&Digest {
        day: date!(2026 - 12 - 06),
        candidates,
    })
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
fn a_digest_has_a_numbered_details_block_per_candidate() {
    let npm_ci = Candidate {
        term: "npm ci".into(),
        ..lock_file()
    };

    assert_eq!(
        digest(vec![lock_file(), npm_ci]),
        "<h3>Concepts from 2026-12-06</h3>\n\
         <details><summary>1. lock file</summary><p>Records exact versions.</p>\
         <p><i>package-lock.json pins zod.</i></p></details>\n\
         <details><summary>2. npm ci</summary><p>Records exact versions.</p>\
         <p><i>package-lock.json pins zod.</i></p></details>"
    );
}

#[test]
fn a_decided_candidate_shows_the_decision_in_its_summary() {
    let summary_of = |decision| {
        let html = digest(vec![Candidate {
            decision: Some(decision),
            ..lock_file()
        }]);
        let start = html.find("<summary>").unwrap() + "<summary>".len();
        html[start..html.find("</summary>").unwrap()].to_string()
    };

    assert_eq!(summary_of(Decision::Kept), "1. lock file — <b>kept</b>");
    assert_eq!(summary_of(Decision::Skipped), "1. lock file — <b>skipped</b>");
    assert_eq!(summary_of(Decision::Known), "1. lock file — <b>known</b>");
}

#[test]
fn a_candidate_without_an_example_has_no_example_paragraph() {
    let html = digest(vec![Candidate {
        example: " ".into(),
        ..lock_file()
    }]);

    assert!(html.ends_with("<summary>1. lock file</summary><p>Records exact versions.</p></details>"));
}

#[test]
fn a_digest_without_candidates_says_so() {
    assert_eq!(
        digest(vec![]),
        "<h3>Concepts from 2026-12-06</h3>\n<p>No new concepts.</p>"
    );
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
        digest(vec![Candidate {
            term: raw.into(),
            definition: raw.into(),
            example: raw.into(),
            decision: None,
        }]),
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
