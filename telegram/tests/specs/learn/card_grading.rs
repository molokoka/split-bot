use learn_graph::ConceptStatus;
use time::macros::date;

use crate::support::{
    LONG_AGO, NOTHING_DUE, TODAY, World, graded_card, open_card, plain_card, transcript, with_card_due_today,
};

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
        let w = World::new();
        w.add_card("lock-file", step, TODAY, LONG_AGO);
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
    let w = World::new();
    w.add_card("lock-file", 1, date!(2026 - 12 - 20), LONG_AGO);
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
    let w = World::new();
    w.add_card("lock-file", 2, TODAY, LONG_AGO);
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
