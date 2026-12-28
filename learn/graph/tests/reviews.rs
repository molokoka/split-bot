mod common;

use common::*;
use learn_core::schedule::{Grade, Step, review};
use learn_graph::{
    CardRepository, ConceptRepository, Review, ReviewRepository, SqliteConceptRepository, SqliteReviewRepository,
};
use time::macros::{date, datetime};
use time::{Date, OffsetDateTime, UtcOffset};

const TODAY: Date = date!(2026 - 12 - 28);
const NOW: OffsetDateTime = datetime!(2026 - 12 - 28 07:00 UTC);
const GRADES: [Grade; 3] = [Grade::Again, Grade::Good, Grade::Easy];

fn reviews(t: &TestDatabase) -> SqliteReviewRepository {
    SqliteReviewRepository::new(t.db.clone())
}

fn grade_at(t: &TestDatabase, card: i64, grade: Grade, reviewed_at: OffsetDateTime) -> bool {
    let day = reviewed_at.to_offset(UtcOffset::UTC).date();
    let placement = review(stored_card(t, card).placement.step, grade, day);
    let taken = Review {
        card,
        reviewed_at,
        grade,
    };
    reviews(t).record(&taken, placement).unwrap()
}

fn review_count(t: &TestDatabase, card: i64) -> i64 {
    t.db.query_row("SELECT COUNT(*) FROM review WHERE card = ?", [card], |row| row.get(0))
        .unwrap()
}

#[test]
fn the_latest_review_of_a_card_is_the_last_one_stored() {
    let t = kept_concepts(&["lock-file", "npm-ci"]);
    let card = cards(&t).add(&a_new_card("lock-file", 0, TODAY)).unwrap();
    let other = cards(&t).add(&a_new_card("npm-ci", 0, TODAY)).unwrap();
    assert_eq!(reviews(&t).latest(card).unwrap(), None);

    let second_day = datetime!(2026 - 12 - 31 08:30:15.25 UTC);
    grade_at(&t, card, Grade::Good, NOW);
    grade_at(&t, card, Grade::Easy, second_day);
    grade_at(&t, other, Grade::Again, second_day);

    assert_eq!(
        reviews(&t).latest(card).unwrap(),
        Some(Review {
            card,
            reviewed_at: second_day,
            grade: Grade::Easy,
        })
    );
}

#[test]
fn a_card_can_be_graded_from_midnight_utc_of_its_due_day() {
    let graded_at = |instant| {
        let t = kept_concepts(&["lock-file"]);
        let card = cards(&t)
            .add(&a_new_card("lock-file", 0, date!(2026 - 12 - 29)))
            .unwrap();
        (grade_at(&t, card, Grade::Good, instant), review_count(&t, card))
    };

    assert_eq!(graded_at(datetime!(2026 - 12 - 28 23:59:59 UTC)), (false, 0));
    assert_eq!(graded_at(datetime!(2026 - 12 - 29 01:59:59 +2)), (false, 0));
    assert_eq!(graded_at(datetime!(2026 - 12 - 29 00:00:00 UTC)), (true, 1));
    assert_eq!(graded_at(datetime!(2026 - 12 - 28 19:00:00 -5)), (true, 1));
}

#[test]
fn a_card_of_a_concept_that_is_not_kept_takes_no_grade() {
    let t = kept_concepts(&["lock-file"]);
    let card = cards(&t).add(&a_new_card("lock-file", 1, TODAY)).unwrap();

    for status in STATUSES_NOT_KEPT {
        set_status(&t, "lock-file", status);
        let before = dump(&t);
        assert!(!grade_at(&t, card, Grade::Good, NOW), "{status:?}");
        assert_eq!(dump(&t), before, "{status:?}");
    }
}

#[test]
fn a_review_that_can_not_move_its_card_is_not_stored() {
    let t = kept_concepts(&["lock-file"]);
    let card = cards(&t).add(&a_new_card("lock-file", 0, TODAY)).unwrap();
    t.db.execute_batch(
        "CREATE TRIGGER reject_card_update BEFORE UPDATE ON card BEGIN SELECT RAISE(ABORT, 'card is stuck'); END",
    )
    .unwrap();
    let before = dump(&t);

    let taken = Review {
        card,
        reviewed_at: NOW,
        grade: Grade::Good,
    };
    let result = reviews(&t).record(&taken, review(Step::FIRST, Grade::Good, TODAY));

    assert_eq!(result.unwrap_err().to_string(), "card is stuck");
    assert_eq!(dump(&t), before);
}

#[test]
fn a_due_card_takes_one_grade_however_often_it_is_tapped() {
    let t = kept_concepts(&["lock-file"]);
    for step in 0..=Step::LAST.index() {
        for first in GRADES {
            for second in GRADES {
                for third in GRADES {
                    let card = cards(&t).add(&a_new_card("lock-file", step, TODAY)).unwrap();

                    let taken = [first, second, third].map(|grade| grade_at(&t, card, grade, NOW));

                    let case = format!("step {step}: {first:?}, {second:?}, {third:?}");
                    assert_eq!(taken, [true, false, false], "{case}");
                    assert_eq!(review_count(&t, card), 1, "{case}");
                    assert_eq!(reviews(&t).latest(card).unwrap().unwrap().grade, first, "{case}");
                    let moved = review(Step::from_index(step).unwrap(), first, TODAY);
                    assert_eq!(stored_card(&t, card).placement, moved, "{case}");
                }
            }
        }
    }
}

#[test]
fn a_concept_becomes_familiar_as_its_card_is_graded() {
    let t = kept_concepts(&["lock-file"]);
    let card = cards(&t).add(&a_new_card("lock-file", 0, TODAY)).unwrap();
    let familiarity = || {
        let ranked = SqliteConceptRepository::new(t.db.clone()).ranked().unwrap();
        ranked[0].familiarity
    };
    let familiarity_after = |grade| {
        let due_day = stored_card(&t, card).placement.due_day;
        assert!(grade_at(&t, card, grade, due_day.midnight().assume_utc()));
        familiarity()
    };

    assert_eq!(familiarity(), 0.0);
    let grades = [Grade::Good, Grade::Good, Grade::Easy, Grade::Again];
    assert_eq!(grades.map(familiarity_after), [0.25, 0.5, 1.0, 0.0]);
}
