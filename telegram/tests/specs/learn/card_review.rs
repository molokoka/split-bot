use std::collections::BTreeSet;

use learn_core::schedule::{Placement, Step};
use learn_graph::{CardKind, CardRepository, ConceptStatus, NewCard, SqliteCardRepository};
use split_telegram::api::Refusal;
use split_telegram::learn::daily::JobOutcome;
use split_telegram::learn::review;
use split_telegram::poll::PollLoop;
use time::Date;
use time::macros::date;

use crate::support::{DAILY_HOUR, OWNER_ID, SendFailure, World};

const TODAY: Date = date!(2026 - 12 - 28);
const LONG_AGO: Date = date!(2026 - 11 - 01);
const BUTTONS: &str = "[Again] [Good] [Easy]";
const NOTHING_DUE: &str = "Nothing to review today.";

type FailSecondSend = fn(&World);

fn with_cards() -> World {
    let w = World::new();
    let learn = w.learn();
    let routes = w
        .owner_routes()
        .on_command("review", review::command(&learn))
        .on_callback(review::CALLBACK_PREFIX, review::tap(&learn));
    let jobs = w
        .daily_jobs()
        .every_day(review::CARDS_JOB, DAILY_HOUR, review::job(&learn));
    let router = w.split_router().with_owner_routes(routes);
    w.run_bot(PollLoop::new(w.api.clone(), router).with_daily_jobs(jobs));
    w
}

fn keep(w: &World, concepts: &[(&str, i64)]) {
    w.import(concepts);
    for (slug, _) in concepts {
        w.decide(slug, ConceptStatus::Kept);
    }
}

fn question(slug: &str) -> String {
    format!("What is “{}”?", slug.replace('-', " "))
}

fn add_card(w: &World, slug: &str, step: u8, due_day: Date, created_day: Date) {
    keep(w, &[(slug, 1)]);
    SqliteCardRepository::new(w.db.clone())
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

fn with_card_due_today() -> World {
    let w = with_cards();
    add_card(&w, "lock-file", 0, TODAY, LONG_AGO);
    w
}

fn with_three_due_cards() -> World {
    let w = with_cards();
    for slug in ["lock-file", "npm-ci", "zod"] {
        add_card(&w, slug, 0, TODAY, LONG_AGO);
    }
    w
}

fn refusal(code: i64, reason: &str) -> Refusal {
    Refusal {
        code: Some(code),
        reason: Some(reason.into()),
    }
}

fn plain_card(message_id: i64, slug: &str) -> String {
    [
        format!("#{message_id} bot:"),
        format!("     <p><b>{}</b></p>", question(slug)),
        format!("     <p><tg-spoiler>What {slug} means.<br>Where {slug} shows up.</tg-spoiler></p>"),
    ]
    .join("\n")
}

fn open_card(message_id: i64, slug: &str) -> String {
    format!("{}\n     {BUTTONS}", plain_card(message_id, slug))
}

fn graded_card(message_id: i64, slug: &str, grade: &str, next_day: &str) -> String {
    format!(
        "{}\n     <p>{grade} · next review {next_day}</p>",
        plain_card(message_id, slug)
    )
}

fn transcript(entries: &[&str]) -> String {
    entries.join("\n")
}

fn questions_in_chat(w: &World) -> Vec<String> {
    w.chat()
        .split("<b>")
        .skip(1)
        .map(|it| it.split("</b>").next().unwrap().to_string())
        .collect()
}

fn questions(slugs: &[&str]) -> Vec<String> {
    slugs.iter().map(|it| question(it)).collect()
}

fn days_recorded(w: &World) -> Vec<String> {
    let mut statement =
        w.db.prepare("SELECT day FROM daily_run WHERE job = 'cards' ORDER BY day")
            .unwrap();
    let days = statement.query_map([], |r| r.get(0)).unwrap();
    days.collect::<Result<_, _>>().unwrap()
}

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
        let w = with_cards();
        if kept_at > "2026-12-28T07:00:00Z" {
            w.poll_at("2026-12-28T07:00:00Z");
        }
        w.set_time(kept_at);
        keep(&w, &[("lock-file", 1)]);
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
        let w = with_cards();
        keep(&w, &[("lock-file", 1)]);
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
        let w = with_cards();
        for slug in ["v", "w", "x", "y", "z"].into_iter().take(made_today) {
            add_card(&w, slug, 0, date!(2026 - 12 - 31), TODAY);
        }
        keep(
            &w,
            &[("a", 1), ("b", 2), ("c", 3), ("d", 4), ("e", 5), ("f", 6), ("g", 7)],
        );

        w.poll();

        assert_eq!(
            questions_in_chat(&w),
            questions(&best_first[..free]),
            "{made_today} made today"
        );
    }
}

#[test]
fn the_daily_job_sends_every_due_card() {
    let w = with_cards();
    add_card(&w, "npm-ci", 1, TODAY, LONG_AGO);
    add_card(&w, "lock-file", 2, date!(2026 - 12 - 27), LONG_AGO);
    add_card(&w, "zod", 0, date!(2026 - 12 - 29), LONG_AGO);

    w.poll_at("2026-12-28T07:00:00Z");
    w.poll_at("2026-12-28T07:00:30Z");
    assert_eq!(
        w.chat(),
        transcript(&[&open_card(1, "lock-file"), &open_card(2, "npm-ci")])
    );

    w.poll_at("2026-12-29T07:00:00Z");
    assert_eq!(
        questions_in_chat(&w),
        questions(&["lock-file", "npm-ci", "lock-file", "npm-ci", "zod"])
    );
}

#[test]
fn the_daily_job_says_nothing_when_no_card_is_due() {
    let w = with_cards();
    add_card(&w, "lock-file", 0, date!(2026 - 12 - 29), LONG_AGO);

    assert_eq!(review::job(&w.learn())(TODAY).unwrap(), JobOutcome::Done);
    w.poll();

    assert_eq!(w.chat(), "");
    assert_eq!(days_recorded(&w), vec!["2026-12-28"]);
}

#[test]
fn review_sends_the_due_cards() {
    let w = with_cards();
    w.set_time("2026-12-28T06:00:00Z");
    add_card(&w, "npm-ci", 1, TODAY, LONG_AGO);
    add_card(&w, "lock-file", 2, date!(2026 - 12 - 27), LONG_AGO);
    add_card(&w, "zod", 0, date!(2026 - 12 - 29), LONG_AGO);

    w.owner_says("/review");

    assert_eq!(
        w.chat(),
        transcript(&["[alice] /review", &open_card(1, "lock-file"), &open_card(2, "npm-ci")])
    );
}

#[test]
fn review_says_when_there_is_nothing_to_do() {
    let w = with_cards();

    w.owner_says("/review");

    assert_eq!(
        w.chat(),
        transcript(&["[alice] /review", &format!("#1 bot: {NOTHING_DUE}")])
    );
}

#[test]
fn review_never_makes_new_cards() {
    let w = with_cards();
    w.set_time("2026-12-28T06:00:00Z");
    keep(&w, &[("lock-file", 1)]);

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
fn a_grade_moves_the_card_and_shows_the_next_day_in_place() {
    for (step, grade, next_day, known) in [
        (0, "Again", "2026-12-29", "0%"),
        (0, "Good", "2026-12-31", "25%"),
        (0, "Easy", "2027-01-04", "50%"),
        (1, "Again", "2026-12-29", "0%"),
        (1, "Good", "2027-01-04", "50%"),
        (1, "Easy", "2027-01-13", "75%"),
        (2, "Again", "2026-12-29", "0%"),
        (2, "Good", "2027-01-13", "75%"),
        (2, "Easy", "2027-02-01", "100%"),
        (3, "Again", "2026-12-29", "0%"),
        (3, "Good", "2027-02-01", "100%"),
        (3, "Easy", "2027-02-01", "100%"),
        (4, "Again", "2026-12-29", "0%"),
        (4, "Good", "2027-02-01", "100%"),
        (4, "Easy", "2027-02-01", "100%"),
    ] {
        let w = with_cards();
        add_card(&w, "lock-file", step, TODAY, LONG_AGO);
        w.poll();

        w.owner_taps(1, grade);
        w.owner_says("/review");

        assert_eq!(
            w.chat(),
            transcript(&[
                &graded_card(1, "lock-file", grade, next_day),
                &format!("[alice] taps [{grade}] on #1"),
                "[alice] /review",
                &format!("#2 bot: {NOTHING_DUE}"),
            ]),
            "{grade} on step {step}"
        );
        assert_eq!(w.api.answered_callbacks(), vec![("cbq1".to_string(), None, false)]);

        w.owner_says("/rank");
        let rank = w.chat_tail(1);
        assert!(rank.contains(&format!(">{known}<")), "{grade} on step {step}: {rank}");
    }
}

#[test]
fn a_late_review_counts_from_the_day_it_happened() {
    let w = with_cards();
    add_card(&w, "lock-file", 1, date!(2026 - 12 - 20), LONG_AGO);
    w.poll();

    w.owner_taps(1, "Good");

    assert_eq!(
        w.chat(),
        transcript(&[
            &graded_card(1, "lock-file", "Good", "2027-01-04"),
            "[alice] taps [Good] on #1"
        ])
    );
}

#[test]
fn grading_a_second_copy_is_refused_and_brings_it_up_to_date() {
    let w = with_card_due_today();
    w.poll();
    w.owner_says("/review");
    w.owner_taps(1, "Good");
    let before = w.vocabulary();

    w.owner_taps(2, "Easy");

    assert_eq!(
        w.chat(),
        transcript(&[
            &graded_card(1, "lock-file", "Good", "2026-12-31"),
            "[alice] /review",
            &graded_card(2, "lock-file", "Good", "2026-12-31"),
            "[alice] taps [Good] on #1",
            "[alice] taps [Easy] on #2",
            "(alert to alice: \"Already reviewed. Next review 2026-12-31.\")",
        ])
    );
    assert!(w.api.answered_callbacks()[1].2);
    assert_eq!(w.vocabulary(), before);
}

#[test]
fn an_older_copy_grades_a_card_that_is_due_again() {
    let w = with_card_due_today();
    w.poll();
    w.owner_says("/review");
    w.owner_taps(1, "Again");
    w.set_time("2026-12-29T06:00:00Z");

    w.owner_taps(2, "Good");

    assert_eq!(
        w.chat(),
        transcript(&[
            &graded_card(1, "lock-file", "Again", "2026-12-29"),
            "[alice] /review",
            &graded_card(2, "lock-file", "Good", "2027-01-01"),
            "[alice] taps [Again] on #1",
            "[alice] taps [Good] on #2",
        ])
    );
}

#[test]
fn a_card_of_a_concept_you_stopped_keeping_can_not_be_graded() {
    let alert = "(alert to alice: \"You no longer keep this concept.\")";
    for status in [ConceptStatus::Skipped, ConceptStatus::Known] {
        let w = with_card_due_today();
        w.poll();
        w.decide("lock-file", status);
        let before = w.vocabulary();

        w.owner_taps(1, "Good");

        assert_eq!(
            w.chat(),
            transcript(&[&plain_card(1, "lock-file"), "[alice] taps [Good] on #1", alert]),
            "never reviewed, {status:?}"
        );
        assert!(w.api.answered_callbacks()[0].2);
        assert_eq!(w.vocabulary(), before);

        for (first_grade, next_day, tapped_at) in [
            ("Again", "2026-12-29", "2026-12-29T06:00:00Z"),
            ("Good", "2026-12-31", "2026-12-28T08:00:00Z"),
        ] {
            let w = with_card_due_today();
            w.poll();
            w.owner_says("/review");
            w.owner_taps(1, first_grade);
            w.decide("lock-file", status);
            w.set_time(tapped_at);
            let before = w.vocabulary();

            w.owner_taps(2, "Easy");

            assert_eq!(
                w.chat(),
                transcript(&[
                    &graded_card(1, "lock-file", first_grade, next_day),
                    "[alice] /review",
                    &graded_card(2, "lock-file", first_grade, next_day),
                    &format!("[alice] taps [{first_grade}] on #1"),
                    "[alice] taps [Easy] on #2",
                    alert,
                ]),
                "reviewed {first_grade}, {status:?}"
            );
            assert_eq!(w.vocabulary(), before);
        }
    }
}

#[test]
fn a_concept_kept_again_continues_where_its_card_was() {
    let w = with_cards();
    add_card(&w, "lock-file", 2, TODAY, LONG_AGO);
    w.decide("lock-file", ConceptStatus::Skipped);
    w.poll_at("2026-12-28T07:00:00Z");
    assert_eq!(w.chat(), "");

    w.decide("lock-file", ConceptStatus::Kept);
    w.poll_at("2026-12-29T07:00:00Z");
    assert_eq!(w.chat(), open_card(1, "lock-file"));

    w.owner_taps(1, "Good");
    assert_eq!(
        w.chat(),
        transcript(&[
            &graded_card(1, "lock-file", "Good", "2027-01-14"),
            "[alice] taps [Good] on #1"
        ])
    );
}

#[test]
fn a_tap_on_a_card_that_does_not_exist_says_so() {
    for data in [
        "learn:card:999:good",
        "learn:card:1:maybe",
        "learn:card:1:good:more",
        "learn:card:1:",
        "learn:card:1",
        "learn:card:one:good",
        "learn:card::good",
        "learn:card:",
        "learn:card",
    ] {
        let w = with_card_due_today();
        w.poll();
        let before = w.vocabulary();

        w.owner_taps_data(1, data);

        assert_eq!(
            w.chat(),
            transcript(&[
                &open_card(1, "lock-file"),
                &format!("[alice] taps [{data}] on #1"),
                "(alert to alice: \"This card no longer exists.\")",
            ])
        );
        assert!(w.api.answered_callbacks()[0].2, "{data}");
        assert_eq!(w.vocabulary(), before, "{data}");
    }
}

#[test]
fn a_card_telegram_rejects_does_not_hold_back_the_others() {
    let w = with_three_due_cards();
    w.set_time("2026-12-28T06:00:00Z");
    w.api
        .refuse_concept("lock file", refusal(400, "Bad Request: can't parse entities"));

    assert_eq!(review::job(&w.learn())(TODAY).unwrap(), JobOutcome::Done);
    assert_eq!(questions_in_chat(&w), questions(&["npm-ci", "zod"]));

    w.owner_says("/review");
    assert_eq!(questions_in_chat(&w), questions(&["npm-ci", "zod", "npm-ci", "zod"]));

    w.api.accept_every_concept();
    w.owner_says("/review");
    assert_eq!(questions_in_chat(&w)[4..], questions(&["lock-file", "npm-ci", "zod"]));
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
        assert_eq!(questions_in_chat(&w), questions(arrived), "{name}");
        assert_eq!(w.api.rich_send_attempts.get(), 2, "{name}");
        assert_eq!(days_recorded(&w), vec!["2026-12-28"], "{name}");

        w.api.accept_every_concept();
        w.poll_at("2026-12-28T07:10:00Z");
        assert_eq!(w.api.rich_send_attempts.get(), 2, "{name}");

        w.owner_says("/review");
        assert_eq!(
            questions_in_chat(&w)[arrived.len()..],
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
        let w = with_cards();
        keep(&w, &[("lock-file", 1)]);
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
fn a_grade_survives_a_failed_edit_and_the_next_tap_repairs_the_message() {
    let w = with_card_due_today();
    w.poll();
    w.api.refuses_edits.set(true);

    w.owner_taps(1, "Good");
    assert_eq!(
        w.chat(),
        transcript(&[&open_card(1, "lock-file"), "[alice] taps [Good] on #1"])
    );
    assert_eq!(w.api.answered_callbacks(), vec![("cbq1".to_string(), None, false)]);

    w.api.refuses_edits.set(false);
    w.owner_taps(1, "Easy");
    assert_eq!(
        w.chat(),
        transcript(&[
            &graded_card(1, "lock-file", "Good", "2026-12-31"),
            "[alice] taps [Good] on #1",
            "[alice] taps [Easy] on #1",
            "(alert to alice: \"Already reviewed. Next review 2026-12-31.\")",
        ])
    );
}

#[test]
fn a_grade_that_can_not_be_stored_leaves_the_card_open_for_another_tap() {
    let w = with_card_due_today();
    w.poll();
    let before = w.vocabulary();
    w.db.execute_batch(
        "CREATE TRIGGER card_can_not_move BEFORE UPDATE ON card \
         BEGIN SELECT RAISE(ABORT, 'simulated failure'); END",
    )
    .unwrap();

    w.owner_taps(1, "Good");
    assert_eq!(
        w.chat(),
        transcript(&[&open_card(1, "lock-file"), "[alice] taps [Good] on #1"])
    );
    assert_eq!(w.vocabulary(), before);

    w.db.execute_batch("DROP TRIGGER card_can_not_move").unwrap();
    w.owner_taps(1, "Good");
    assert_eq!(
        w.chat(),
        transcript(&[
            &graded_card(1, "lock-file", "Good", "2026-12-31"),
            "[alice] taps [Good] on #1",
            "[alice] taps [Good] on #1",
        ])
    );
}

#[test]
fn a_daily_job_that_fails_in_the_database_sends_nothing_and_can_run_again() {
    let w = with_cards();
    keep(
        &w,
        &[("a", 7), ("b", 6), ("c", 5), ("d", 4), ("e", 3), ("f", 2), ("g", 1)],
    );
    w.db.execute_batch(
        "CREATE TRIGGER third_card_fails BEFORE INSERT ON card WHEN (SELECT COUNT(*) FROM card) = 2 \
         BEGIN SELECT RAISE(ABORT, 'simulated failure'); END",
    )
    .unwrap();

    w.poll_at("2026-12-28T07:00:00Z");
    assert_eq!(w.chat(), "");
    assert_eq!(days_recorded(&w), Vec::<String>::new());

    w.db.execute_batch("DROP TRIGGER third_card_fails").unwrap();
    w.poll_at("2026-12-28T07:09:59Z");
    assert_eq!(w.chat(), "");
    w.poll_at("2026-12-28T07:10:00Z");
    assert_eq!(questions_in_chat(&w), questions(&["a", "b", "c", "d", "e"]));
    assert_eq!(days_recorded(&w), vec!["2026-12-28"]);
}

#[test]
fn running_the_job_again_never_makes_more_than_five_cards_a_day() {
    let w = with_cards();
    let send = review::job(&w.learn());

    for (kept, cards) in [
        (&[("a", 1), ("b", 1), ("c", 1)][..], &["a", "b", "c"][..]),
        (&[("d", 1), ("e", 1), ("f", 1), ("g", 1)], &["a", "b", "c", "d", "e"]),
        (&[("best", 9)], &["a", "b", "c", "d", "e"]),
    ] {
        keep(&w, kept);
        assert_eq!(send(TODAY).unwrap(), JobOutcome::Done);
        let shown: BTreeSet<String> = questions_in_chat(&w).into_iter().collect();
        assert_eq!(shown, questions(cards).into_iter().collect());
    }
}
