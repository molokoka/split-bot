mod common;

use common::*;
use learn_graph::{Card, CardKind, CardRepository, ConceptStatus, NewCard};
use time::Date;
use time::macros::date;

const TODAY: Date = date!(2026 - 12 - 28);

fn without_card(t: &TestDatabase, kind: CardKind, limit: usize) -> Vec<String> {
    cards(t)
        .kept_without_card(kind, limit)
        .unwrap()
        .into_iter()
        .map(|it| it.slug)
        .collect()
}

fn due(t: &TestDatabase) -> Vec<i64> {
    cards(t).due(TODAY).unwrap().into_iter().map(|it| it.id).collect()
}

#[test]
fn a_stored_card_is_found_by_its_id_with_the_status_of_its_concept() {
    let t = kept_concepts(&["lock-file", "npm-ci"]);
    cards(&t).add(&a_new_card("npm-ci", 0, TODAY)).unwrap();
    let id = cards(&t).add(&a_new_card("lock-file", 3, TODAY)).unwrap();
    set_status(&t, "lock-file", ConceptStatus::Skipped);

    let new_card = a_new_card("lock-file", 3, TODAY);
    assert_eq!(
        cards(&t).find(id).unwrap(),
        Some(Card {
            id,
            concept: new_card.concept,
            concept_status: ConceptStatus::Skipped,
            kind: new_card.kind,
            front: new_card.front,
            back: new_card.back,
            placement: new_card.placement,
            created_day: new_card.created_day,
        })
    );
    assert_eq!(cards(&t).find(id + 1).unwrap(), None);
}

#[test]
fn only_the_cards_made_on_a_day_count_for_that_day() {
    let t = kept_concepts(&["lock-file", "npm-ci", "zod"]);
    for (slug, created_day) in [("lock-file", date!(2026 - 12 - 27)), ("npm-ci", TODAY), ("zod", TODAY)] {
        let card = NewCard {
            created_day,
            ..a_new_card(slug, 0, TODAY)
        };
        cards(&t).add(&card).unwrap();
    }

    let made = [date!(2026 - 12 - 27), TODAY, date!(2026 - 12 - 29)].map(|day| cards(&t).created_on(day).unwrap());
    assert_eq!(made, [1, 2, 0]);
}

#[test]
fn the_best_ranked_kept_concepts_without_a_card_come_first() {
    let t = kept_concepts(&["lock-file", "npm-ci", "semver", "zod"]);
    let mentions = vec![mention("zod", "s2", "/split", 9), mention("semver", "s2", "/split", 4)];
    import(&t, &day_file("2026-12-27", vec![], mentions));

    assert_eq!(
        without_card(&t, CardKind::Recognition, 5),
        ["zod", "semver", "lock-file", "npm-ci"]
    );
    assert_eq!(
        without_card(&t, CardKind::Recognition, 3),
        ["zod", "semver", "lock-file"]
    );
    assert!(without_card(&t, CardKind::Recognition, 0).is_empty());
}

#[test]
fn a_concept_that_has_a_card_gets_no_second_one() {
    let t = kept_concepts(&["lock-file", "npm-ci"]);

    cards(&t).add(&a_new_card("lock-file", 0, TODAY)).unwrap();

    assert_eq!(without_card(&t, CardKind::Recognition, 5), ["npm-ci"]);
    assert_eq!(without_card(&t, CardKind::Production, 5), ["lock-file", "npm-ci"]);
}

#[test]
fn only_kept_concepts_become_cards() {
    let t = kept_concepts(&["lock-file"]);
    assert_eq!(without_card(&t, CardKind::Recognition, 5), ["lock-file"]);

    for status in STATUSES_NOT_KEPT {
        set_status(&t, "lock-file", status);
        assert!(without_card(&t, CardKind::Recognition, 5).is_empty(), "{status:?}");
    }
}

#[test]
fn cards_due_today_or_earlier_are_due_oldest_first() {
    let t = kept_concepts(&["lock-file", "npm-ci", "semver", "zod"]);
    let add = |slug, due_day| cards(&t).add(&a_new_card(slug, 1, due_day)).unwrap();
    let today = add("lock-file", TODAY);
    let also_today = add("npm-ci", TODAY);
    let _tomorrow = add("semver", date!(2026 - 12 - 29));
    let yesterday = add("zod", date!(2026 - 12 - 27));

    assert_eq!(due(&t), [yesterday, today, also_today]);
}

#[test]
fn cards_of_concepts_that_are_not_kept_are_not_due() {
    let t = kept_concepts(&["lock-file"]);
    let id = cards(&t).add(&a_new_card("lock-file", 1, TODAY)).unwrap();

    for status in STATUSES_NOT_KEPT {
        set_status(&t, "lock-file", status);
        assert!(due(&t).is_empty(), "{status:?}");
    }

    set_status(&t, "lock-file", ConceptStatus::Kept);
    assert_eq!(due(&t), [id]);
}
