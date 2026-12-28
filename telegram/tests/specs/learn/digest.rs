use learn_graph::ConceptStatus;
use split_telegram::api::Refusal;

use crate::support::{OWNER_ID, SendFailure, World, concept_message};

fn with_two_concepts() -> World {
    let w = World::new();
    w.import(&[("npm-ci", 1), ("lock-file", 3)]);
    w
}

fn two_concepts() -> String {
    [
        concept_message(1, "lock-file", ConceptStatus::Candidate),
        concept_message(2, "npm-ci", ConceptStatus::Candidate),
    ]
    .join("\n")
}

fn concepts(numbers: impl IntoIterator<Item = usize>) -> Vec<String> {
    numbers.into_iter().map(|it| format!("concept {it:02}")).collect()
}

fn refusal(code: impl Into<Option<i64>>, reason: &str) -> Refusal {
    Refusal {
        code: code.into(),
        reason: Some(reason.into()),
    }
}

fn rejection() -> Refusal {
    refusal(400, "Bad Request: can't parse entities")
}

fn days_recorded(w: &World) -> Vec<String> {
    let mut statement =
        w.db.prepare("SELECT day FROM daily_run WHERE job = 'digest' ORDER BY day")
            .unwrap();
    let days = statement.query_map([], |r| r.get(0)).unwrap();
    days.collect::<Result<_, _>>().unwrap()
}

#[test]
fn nothing_is_sent_before_the_hour_on_a_finished_day_or_without_candidates() {
    let cases: [(&str, usize, &[&str], usize); 6] = [
        ("before the hour", 11, &["2026-12-28T06:59:59Z"], 0),
        ("on the hour", 11, &["2026-12-28T07:00:00Z"], 5),
        ("late in the day", 11, &["2026-12-28T23:59:59Z"], 5),
        (
            "a finished day",
            11,
            &["2026-12-28T07:00:00Z", "2026-12-28T07:00:30Z", "2026-12-28T23:59:59Z"],
            5,
        ),
        ("no candidates", 0, &["2026-12-28T07:00:00Z"], 0),
        (
            "no candidates all day",
            0,
            &["2026-12-28T07:00:00Z", "2026-12-28T23:59:59Z"],
            0,
        ),
    ];
    for (name, candidates, rounds, expected) in cases {
        let w = World::new();
        w.import_many(candidates);
        for round in rounds {
            w.poll_at(round);
        }
        assert_eq!(w.concepts_in_chat(), concepts(1..=expected), "{name}");
    }
}

#[test]
fn each_candidate_gets_its_own_message_in_the_owners_private_chat_by_priority() {
    let w = with_two_concepts();

    w.poll_at("2026-12-28T07:00:00Z");

    assert_eq!(w.chat(), two_concepts());
    let chats: Vec<i64> = w.api.sent_rich_messages().into_iter().map(|it| it.0).collect();
    assert_eq!(chats, vec![OWNER_ID; 2]);
    assert_eq!(days_recorded(&w), vec!["2026-12-28"]);
}

#[test]
fn after_a_failed_send_only_the_missing_concepts_are_sent_ten_minutes_later() {
    for failing in [1, 3] {
        let w = World::new();
        w.import_many(5);
        w.api.fail_rich_send(failing, SendFailure::Unreachable);

        w.poll_at("2026-12-28T07:00:00Z");
        w.import(&[("zod", 50)]);
        w.poll_at("2026-12-28T07:09:59Z");
        assert_eq!(w.concepts_in_chat(), concepts(1..failing), "send {failing} fails");
        assert_eq!(days_recorded(&w), Vec::<String>::new());

        w.poll_at("2026-12-28T07:10:00Z");
        assert_eq!(w.concepts_in_chat(), concepts(1..=5), "send {failing} fails");
        assert_eq!(days_recorded(&w), vec!["2026-12-28"]);
    }
}

#[test]
fn concepts_not_confirmed_come_back_the_next_day_and_confirmed_ones_do_not() {
    let w = World::new();
    w.import_many(6);
    w.api.fail_rich_send(3, SendFailure::Unreachable);
    w.poll_at("2026-12-28T07:00:00Z");
    for hour in 8..24 {
        w.api.fail_rich_send(1, SendFailure::Unreachable);
        w.poll_at(&format!("2026-12-28T{hour:02}:00:00Z"));
    }
    assert_eq!(w.concepts_in_chat(), concepts([1, 2]));
    w.import(&[("zod", 50)]);

    w.poll_at("2026-12-29T07:00:00Z");

    let mut expected = concepts([1, 2]);
    expected.push("zod".into());
    expected.extend(concepts([3, 4, 5, 6]));
    assert_eq!(w.concepts_in_chat(), expected);
    assert_eq!(days_recorded(&w), vec!["2026-12-29"]);
}

#[test]
fn a_rejected_concept_is_skipped_and_tried_again_the_next_day() {
    let without_reason = Refusal {
        code: Some(400),
        reason: None,
    };
    let cases: [(&str, usize, &[usize], Refusal); 6] = [
        ("the first", 5, &[1], rejection()),
        ("the second", 5, &[2], rejection()),
        ("the last", 5, &[5], rejection()),
        ("the only one", 1, &[1], rejection()),
        ("all five", 5, &[1, 2, 3, 4, 5], rejection()),
        ("without a reason", 5, &[2], without_reason),
    ];
    for (name, count, rejected, refusal) in cases {
        let w = World::new();
        w.import_many(count);
        for term in concepts(rejected.iter().copied()) {
            w.api.refuse_concept(&term, refusal.clone());
        }
        let mut expected = concepts((1..=count).filter(|it| !rejected.contains(it)));

        w.poll_at("2026-12-28T07:00:00Z");
        assert_eq!(w.concepts_in_chat(), expected, "{name}");
        assert_eq!(days_recorded(&w), vec!["2026-12-28"], "{name}");

        w.poll_at("2026-12-28T07:10:00Z");
        assert_eq!(w.api.rich_send_attempts.get(), count, "{name}");

        w.api.accept_every_concept();
        w.poll_at("2026-12-29T07:00:00Z");
        expected.extend(concepts(rejected.iter().copied()));
        assert_eq!(w.concepts_in_chat(), expected, "{name}");
    }
}

#[test]
fn a_stop_after_a_rejection_tries_every_missing_concept_again() {
    let w = World::new();
    w.import_many(5);
    w.api.refuse_concept("concept 02", rejection());
    w.api
        .refuse_concept("concept 04", refusal(429, "Too Many Requests: retry after 5"));

    w.poll_at("2026-12-28T07:00:00Z");
    assert_eq!(w.concepts_in_chat(), concepts([1, 3]));
    assert_eq!(w.api.rich_send_attempts.get(), 4);
    assert_eq!(days_recorded(&w), Vec::<String>::new());

    w.api.accept_every_concept();
    w.poll_at("2026-12-28T07:10:00Z");
    assert_eq!(w.concepts_in_chat(), concepts([1, 3, 2, 4, 5]));
    assert_eq!(days_recorded(&w), vec!["2026-12-28"]);
}

#[test]
fn anything_but_a_rejected_message_stops_the_sending() {
    let cases = [
        Some(refusal(401, "Unauthorized")),
        Some(refusal(403, "Forbidden: bot was blocked by the user")),
        Some(refusal(404, "Not Found")),
        Some(refusal(429, "Too Many Requests: retry after 5")),
        Some(refusal(500, "Internal Server Error")),
        Some(refusal(None, "Something broke")),
        Some(refusal(400, "Bad Request: chat not found")),
        Some(refusal(400, "BAD REQUEST: Chat Not Found")),
        None,
    ];
    for case in cases {
        let name = case.as_ref().map_or("unreachable".into(), Refusal::to_string);
        let w = World::new();
        w.import_many(5);
        match case {
            Some(refusal) => w.api.refuse_concept("concept 02", refusal),
            None => w.api.fail_rich_send(2, SendFailure::Unreachable),
        }

        w.poll_at("2026-12-28T07:00:00Z");
        w.poll_at("2026-12-28T07:09:59Z");
        assert_eq!(w.concepts_in_chat(), concepts([1]), "{name}");
        assert_eq!(w.api.rich_send_attempts.get(), 2, "{name}");
        assert_eq!(days_recorded(&w), Vec::<String>::new(), "{name}");

        w.api.accept_every_concept();
        w.poll_at("2026-12-28T07:10:00Z");
        assert_eq!(w.concepts_in_chat(), concepts(1..=5), "{name}");
        assert_eq!(days_recorded(&w), vec!["2026-12-28"], "{name}");
    }
}

#[test]
fn concepts_below_five_rejected_ones_wait_until_those_are_accepted() {
    let w = World::new();
    w.import_many(6);
    for term in concepts(1..=5) {
        w.api.refuse_concept(&term, rejection());
    }
    w.poll_at("2026-12-28T07:00:00Z");
    w.poll_at("2026-12-29T07:00:00Z");
    assert_eq!(w.chat(), "");
    assert_eq!(days_recorded(&w), vec!["2026-12-28", "2026-12-29"]);

    w.api.accept_every_concept();
    w.poll_at("2026-12-30T07:00:00Z");
    assert_eq!(w.concepts_in_chat(), concepts(1..=5));

    w.poll_at("2026-12-31T07:00:00Z");
    assert_eq!(w.concepts_in_chat(), concepts(1..=6));
}

#[test]
fn a_list_that_is_fully_confirmed_is_recorded_without_sending() {
    let w = with_two_concepts();
    w.poll_at("2026-12-28T07:00:00Z");
    w.db.execute("DELETE FROM daily_run", []).unwrap();
    w.start_bot();

    w.poll_at("2026-12-28T07:00:30Z");

    assert_eq!(w.chat(), two_concepts());
    assert_eq!(days_recorded(&w), vec!["2026-12-28"]);
}

#[test]
fn an_import_after_an_empty_morning_is_still_sent_that_day() {
    let w = World::new();
    w.poll_at("2026-12-28T07:00:00Z");
    assert_eq!(w.chat(), "");

    w.set_time("2026-12-28T10:05:00Z");
    w.import(&[("npm-ci", 1), ("lock-file", 3)]);
    w.poll_at("2026-12-28T10:05:30Z");
    assert_eq!(w.chat(), two_concepts());
}

#[test]
fn an_import_after_the_day_is_done_waits_for_the_next_day() {
    let w = with_two_concepts();
    w.poll_at("2026-12-28T07:00:00Z");
    w.import(&[("zod", 50)]);

    w.poll_at("2026-12-28T10:05:00Z");
    assert_eq!(w.concepts_in_chat(), vec!["lock file", "npm ci"]);

    w.poll_at("2026-12-29T07:00:00Z");
    assert_eq!(w.concepts_in_chat(), vec!["lock file", "npm ci", "zod"]);
}

#[test]
fn a_day_the_bot_was_down_is_not_made_up_for() {
    let w = World::new();
    w.set_time("2026-12-27T12:00:00Z");
    w.import_many(11);

    w.poll_at("2026-12-29T08:00:00Z");
    w.poll_at("2026-12-29T23:59:59Z");

    assert_eq!(w.concepts_in_chat(), concepts(1..=5));
    assert_eq!(days_recorded(&w), vec!["2026-12-29"]);
}

#[test]
fn a_long_explanation_is_cut() {
    for (length, expected) in [(1000, "é".repeat(1000)), (1001, format!("{}…", "é".repeat(999)))] {
        let w = with_two_concepts();
        let long = "é".repeat(length);
        w.db.execute(
            "UPDATE concept SET definition = ?1, example = ?1 WHERE slug = 'lock-file'",
            [&long],
        )
        .unwrap();

        w.poll();

        let chat = w.chat();
        assert!(
            chat.contains(&format!("     <p>{expected}</p>\n     <p><i>{expected}</i></p>\n")),
            "{length}"
        );
    }
}

#[test]
fn restarts_and_failures_never_repeat_a_confirmed_concept() {
    let w = World::new();
    w.import_many(12);
    let refused_sends = [Some(3), Some(1), Some(2), None];

    for day in 28..=29 {
        let mut refused_sends = refused_sends.iter().cycle();
        for hour in 0..24 {
            for minute in [0, 10, 20, 30, 40, 50] {
                w.set_time(&format!("2026-12-{day}T{hour:02}:{minute:02}:00Z"));
                w.start_bot();
                if hour >= 7
                    && let Some(nth) = refused_sends.next().unwrap()
                {
                    w.api.fail_rich_send(*nth, SendFailure::Unreachable);
                }
                w.poll();
                w.api.send_failure.set(None);
            }
        }
    }

    assert_eq!(w.concepts_in_chat(), concepts(1..=10));
    let longest_day: i64 =
        w.db.query_row(
            "SELECT MAX(size) FROM (SELECT COUNT(*) AS size FROM digest_entry GROUP BY day)",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(longest_day, 5);
}

#[test]
fn both_copies_of_a_repeated_concept_work() {
    let w = World::new();
    w.import(&[("npm-ci", 2), ("lock-file", 3), ("zod", 1)]);
    w.api.fail_rich_send(2, SendFailure::AnswerLost);
    w.poll_at("2026-12-28T07:00:00Z");
    assert_eq!(w.concepts_in_chat(), vec!["lock file", "npm ci"]);
    w.poll_at("2026-12-28T07:10:00Z");
    assert_eq!(w.concepts_in_chat(), vec!["lock file", "npm ci", "npm ci", "zod"]);

    w.owner_taps(2, "Keep");
    assert_eq!(w.status_of("npm-ci"), ConceptStatus::Kept);
    assert_eq!(
        w.concepts_in_chat(),
        vec!["lock file", "npm ci — kept", "npm ci", "zod"]
    );

    w.owner_taps(3, "Skip");
    assert_eq!(w.status_of("npm-ci"), ConceptStatus::Skipped);
    assert_eq!(
        w.concepts_in_chat(),
        vec!["lock file", "npm ci — kept", "npm ci — skipped", "zod"]
    );
}
