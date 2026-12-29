use std::collections::BTreeSet;

use time::macros::date;

use crate::support::{
    BUTTONS, LONG_AGO, NOTHING_DUE, OWNER_ID, SendFailure, TODAY, World, open_card, questions, refusal, transcript,
    with_three_due_cards,
};

type FailSecondSend = fn(&World);

#[test]
fn a_kept_concept_arrives_as_a_card_with_the_next_daily_job() {
    let cases: [(&str, &[&str], &str); 2] = [
        (
            "2026-12-28T06:00:00Z",
            &["2026-12-28T06:59:59Z"],
            "2026-12-28T07:00:00Z",
        ),
        (
            "2026-12-28T09:00:00Z",
            &["2026-12-28T23:59:59Z", "2026-12-29T06:59:59Z"],
            "2026-12-29T07:00:00Z",
        ),
    ];
    for (kept_at, silent_rounds, arrives_at) in cases {
        let w = World::new();
        if kept_at > "2026-12-28T07:00:00Z" {
            w.poll_at("2026-12-28T07:00:00Z");
        }
        w.set_time(kept_at);
        w.keep(&[("lock-file", 1)]);
        for round in silent_rounds {
            w.poll_at(round);
            assert_eq!(w.chat(), "", "kept at {kept_at}, {round}");
        }

        w.poll_at(arrives_at);

        assert_eq!(w.chat(), open_card(1, "lock-file"), "kept at {kept_at}");
        assert_eq!(w.api.sent_rich_messages()[0].0, OWNER_ID);
    }
}

#[test]
fn the_answer_is_the_definition_and_the_example_when_there_is_one() {
    for (example, answer) in [
        ("It pins zod.", "What lock-file means.<br>It pins zod."),
        ("", "What lock-file means."),
        (" \n ", "What lock-file means."),
    ] {
        let w = World::new();
        w.keep(&[("lock-file", 1)]);
        w.db.execute("UPDATE concept SET example = ?", [example]).unwrap();

        w.poll();

        assert_eq!(
            w.chat(),
            transcript(&[
                "#1 bot:",
                "     <p><b>What is “lock file”?</b></p>",
                &format!("     <p><tg-spoiler>{answer}</tg-spoiler></p>"),
                &format!("     {BUTTONS}"),
            ]),
            "{example:?}"
        );
    }
}

#[test]
fn only_the_best_ranked_concepts_get_the_free_places_of_the_day() {
    let best_first = ["g", "f", "e", "d", "c"];
    for (made_today, free) in [(0, 5), (4, 1), (5, 0)] {
        let w = World::new();
        for slug in ["v", "w", "x", "y", "z"].into_iter().take(made_today) {
            w.add_card(slug, 0, date!(2026 - 12 - 31), TODAY);
        }
        w.keep(&[("a", 1), ("b", 2), ("c", 3), ("d", 4), ("e", 5), ("f", 6), ("g", 7)]);

        w.poll();

        assert_eq!(
            w.questions_in_chat(),
            questions(&best_first[..free]),
            "{made_today} made today"
        );
    }
}

#[test]
fn the_daily_job_sends_every_due_card() {
    let w = World::new();
    w.add_card("npm-ci", 1, TODAY, LONG_AGO);
    w.add_card("lock-file", 2, date!(2026 - 12 - 27), LONG_AGO);
    w.add_card("zod", 0, date!(2026 - 12 - 29), LONG_AGO);

    w.poll_at("2026-12-28T07:00:00Z");
    w.poll_at("2026-12-28T07:00:30Z");
    assert_eq!(
        w.chat(),
        transcript(&[&open_card(1, "lock-file"), &open_card(2, "npm-ci")])
    );

    w.poll_at("2026-12-29T07:00:00Z");
    assert_eq!(
        w.questions_in_chat(),
        questions(&["lock-file", "npm-ci", "lock-file", "npm-ci", "zod"])
    );
}

#[test]
fn the_daily_job_says_nothing_when_no_card_is_due() {
    let w = World::new();
    w.add_card("lock-file", 0, date!(2026 - 12 - 29), LONG_AGO);

    w.poll();

    assert_eq!(w.chat(), "");
    assert_eq!(w.days_recorded("cards"), vec!["2026-12-28"]);
}

#[test]
fn review_sends_the_due_cards() {
    let w = World::new();
    w.set_time("2026-12-28T06:00:00Z");
    w.add_card("npm-ci", 1, TODAY, LONG_AGO);
    w.add_card("lock-file", 2, date!(2026 - 12 - 27), LONG_AGO);
    w.add_card("zod", 0, date!(2026 - 12 - 29), LONG_AGO);

    w.owner_says("/review");

    assert_eq!(
        w.chat(),
        transcript(&["[alice] /review", &open_card(1, "lock-file"), &open_card(2, "npm-ci")])
    );
}

#[test]
fn review_says_when_there_is_nothing_to_do() {
    let w = World::new();

    w.owner_says("/review");

    assert_eq!(
        w.chat(),
        transcript(&["[alice] /review", &format!("#1 bot: {NOTHING_DUE}")])
    );
}

#[test]
fn review_never_makes_new_cards() {
    let w = World::new();
    w.set_time("2026-12-28T06:00:00Z");
    w.keep(&[("lock-file", 1)]);

    w.owner_says("/review");
    w.poll_at("2026-12-28T07:00:00Z");

    assert_eq!(
        w.chat(),
        transcript(&[
            "[alice] /review",
            &format!("#1 bot: {NOTHING_DUE}"),
            &open_card(2, "lock-file")
        ])
    );
}

#[test]
fn a_card_telegram_rejects_does_not_hold_back_the_others() {
    let w = with_three_due_cards();
    w.api
        .refuse_concept("lock file", refusal(400, "Bad Request: can't parse entities"));

    w.poll();
    assert_eq!(w.questions_in_chat(), questions(&["npm-ci", "zod"]));
    assert_eq!(w.days_recorded("cards"), vec!["2026-12-28"]);

    w.owner_says("/review");
    assert_eq!(w.questions_in_chat(), questions(&["npm-ci", "zod", "npm-ci", "zod"]));

    w.api.accept_every_concept();
    w.owner_says("/review");
    assert_eq!(w.questions_in_chat()[4..], questions(&["lock-file", "npm-ci", "zod"]));
}

#[test]
fn the_cards_job_stops_for_the_day_when_telegram_can_not_be_reached() {
    let cases: [(&str, FailSecondSend, &[&str]); 4] = [
        (
            "unreachable",
            |w| w.api.fail_rich_send(2, SendFailure::Unreachable),
            &["lock-file"],
        ),
        (
            "answer lost",
            |w| w.api.fail_rich_send(2, SendFailure::AnswerLost),
            &["lock-file", "npm-ci"],
        ),
        (
            "rate limit",
            |w| {
                w.api
                    .refuse_concept("npm ci", refusal(429, "Too Many Requests: retry after 5"));
            },
            &["lock-file"],
        ),
        (
            "chat not found",
            |w| {
                w.api
                    .refuse_concept("npm ci", refusal(400, "Bad Request: chat not found"));
            },
            &["lock-file"],
        ),
    ];
    for (name, fail_second_send, arrived) in cases {
        let w = with_three_due_cards();
        fail_second_send(&w);

        w.poll_at("2026-12-28T07:00:00Z");
        assert_eq!(w.questions_in_chat(), questions(arrived), "{name}");
        assert_eq!(w.api.rich_send_attempts.get(), 2, "{name}");
        assert_eq!(w.days_recorded("cards"), vec!["2026-12-28"], "{name}");

        w.api.accept_every_concept();
        w.poll_at("2026-12-28T07:10:00Z");
        assert_eq!(w.api.rich_send_attempts.get(), 2, "{name}");

        w.owner_says("/review");
        assert_eq!(
            w.questions_in_chat()[arrived.len()..],
            questions(&["lock-file", "npm-ci", "zod"]),
            "{name}"
        );
    }
}

#[test]
fn review_stops_when_telegram_can_not_be_reached() {
    let w = with_three_due_cards();
    w.set_time("2026-12-28T06:00:00Z");
    w.api.fail_rich_send(1, SendFailure::Unreachable);

    w.owner_says("/review");

    assert_eq!(w.chat(), "[alice] /review");
    assert_eq!(w.api.rich_send_attempts.get(), 1);
}

#[test]
fn a_long_answer_is_cut_when_the_card_is_shown() {
    let whole = |letter: &str| letter.repeat(1000);
    let too_long = |letter: &str| letter.repeat(1001);
    let cut = |letter: &str| format!("{}…", letter.repeat(999));
    for (definition, example, shown) in [
        (whole("é"), whole("ż"), format!("{}<br>{}", whole("é"), whole("ż"))),
        (too_long("é"), whole("ż"), format!("{}<br>{}", cut("é"), whole("ż"))),
        (whole("é"), too_long("ż"), format!("{}<br>{}", whole("é"), cut("ż"))),
        (too_long("é"), too_long("ż"), format!("{}<br>{}", cut("é"), cut("ż"))),
        (too_long("é"), String::new(), cut("é")),
    ] {
        let w = World::new();
        w.keep(&[("lock-file", 1)]);
        w.db.execute(
            "UPDATE concept SET definition = ?, example = ?",
            [&definition, &example],
        )
        .unwrap();
        let card = [
            "#1 bot:".to_string(),
            "     <p><b>What is “lock file”?</b></p>".to_string(),
            format!("     <p><tg-spoiler>{shown}</tg-spoiler></p>"),
        ]
        .join("\n");

        w.poll();
        assert_eq!(w.chat(), format!("{card}\n     {BUTTONS}"));

        w.owner_taps(1, "Good");
        assert_eq!(
            w.chat(),
            transcript(&[
                &card,
                "     <p>Good · next review 2026-12-31</p>",
                "[alice] taps [Good] on #1"
            ])
        );

        let stored: String = w.db.query_row("SELECT back FROM card", [], |r| r.get(0)).unwrap();
        let full = if example.is_empty() {
            definition
        } else {
            format!("{definition}\n{example}")
        };
        assert_eq!(stored, full);
    }
}

#[test]
fn a_daily_job_that_fails_in_the_database_sends_nothing_and_can_run_again() {
    let w = World::new();
    w.keep(&[("a", 7), ("b", 6), ("c", 5), ("d", 4), ("e", 3), ("f", 2), ("g", 1)]);
    w.db.execute_batch(
        "CREATE TRIGGER third_card_fails BEFORE INSERT ON card WHEN (SELECT COUNT(*) FROM card) = 2 \
         BEGIN SELECT RAISE(ABORT, 'simulated failure'); END",
    )
    .unwrap();

    w.poll_at("2026-12-28T07:00:00Z");
    assert_eq!(w.chat(), "");
    assert_eq!(w.days_recorded("cards"), Vec::<String>::new());

    w.db.execute_batch("DROP TRIGGER third_card_fails").unwrap();
    w.poll_at("2026-12-28T07:09:59Z");
    assert_eq!(w.chat(), "");
    w.poll_at("2026-12-28T07:10:00Z");
    assert_eq!(w.questions_in_chat(), questions(&["a", "b", "c", "d", "e"]));
    assert_eq!(w.days_recorded("cards"), vec!["2026-12-28"]);
}

#[test]
fn running_the_job_again_never_makes_more_than_five_cards_a_day() {
    let w = World::new();

    for (kept, cards) in [
        (&[("a", 1), ("b", 1), ("c", 1)][..], &["a", "b", "c"][..]),
        (&[("d", 1), ("e", 1), ("f", 1), ("g", 1)], &["a", "b", "c", "d", "e"]),
        (&[("best", 9)], &["a", "b", "c", "d", "e"]),
    ] {
        w.keep(kept);
        w.db.execute("DELETE FROM daily_run", []).unwrap();
        w.poll();
        assert_eq!(w.days_recorded("cards"), vec!["2026-12-28"]);
        let shown: BTreeSet<String> = w.questions_in_chat().into_iter().collect();
        assert_eq!(shown, questions(cards).into_iter().collect());
    }
}
