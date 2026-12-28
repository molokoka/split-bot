use learn_core::schedule::{Grade, Placement, Step, new_cards_allowed, place_new_card, review};
use time::Date;
use time::macros::date;

const TODAY: Date = date!(2026 - 12 - 28);

fn step(index: u8) -> Step {
    Step::from_index(index).unwrap()
}

fn step_after(from: u8, grade: Grade) -> u8 {
    review(step(from), grade, TODAY).step.index()
}

#[test]
fn the_steps_are_1_3_7_16_and_35_days() {
    let days: Vec<i64> = (0..=Step::LAST.index()).map(|it| step(it).days()).collect();

    assert_eq!(days, [1, 3, 7, 16, 35]);
}

#[test]
fn an_index_past_the_last_step_is_not_a_step() {
    assert_eq!(Step::from_index(4), Some(Step::LAST));
    assert_eq!(Step::from_index(5), None);
}

#[test]
fn good_moves_a_card_one_step_forward() {
    assert_eq!([0, 1, 2, 3].map(|it| step_after(it, Grade::Good)), [1, 2, 3, 4]);
}

#[test]
fn easy_moves_a_card_two_steps_forward() {
    assert_eq!([0, 1, 2].map(|it| step_after(it, Grade::Easy)), [2, 3, 4]);
}

#[test]
fn again_moves_a_card_back_to_the_first_step() {
    assert_eq!([0, 1, 2, 3, 4].map(|it| step_after(it, Grade::Again)), [0; 5]);
}

#[test]
fn a_card_never_moves_past_the_last_step() {
    assert_eq!(step_after(4, Grade::Good), 4);
    assert_eq!(step_after(4, Grade::Easy), 4);
    assert_eq!(step_after(3, Grade::Easy), 4);
}

#[test]
fn a_reviewed_card_is_due_its_new_steps_days_after_the_review() {
    let due = |from, grade| review(step(from), grade, TODAY).due_day;

    assert_eq!(due(0, Grade::Good), date!(2026 - 12 - 31));
    assert_eq!(due(0, Grade::Easy), date!(2027 - 01 - 04));
    assert_eq!(due(4, Grade::Good), date!(2027 - 02 - 01));
    assert_eq!(due(3, Grade::Again), date!(2026 - 12 - 29));
}

#[test]
fn a_new_card_starts_on_the_first_step() {
    assert_eq!(
        place_new_card(TODAY),
        Placement {
            step: Step::FIRST,
            due_day: date!(2026 - 12 - 29)
        }
    );
}

#[test]
fn at_most_five_cards_are_created_a_day() {
    assert_eq!([0, 3, 5, 9].map(new_cards_allowed), [5, 2, 0, 0]);
}
