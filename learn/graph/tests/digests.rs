mod common;

use common::*;
use learn_graph::{
    ConceptRepository, ConceptStatus, DailyRunRepository, DigestRepository, SqliteConceptRepository,
    SqliteDailyRunRepository, SqliteDigestRepository,
};
use time::Date;
use time::macros::date;

const TODAY: Date = date!(2026 - 12 - 28);

fn slug(number: usize) -> String {
    format!("concept-{number:02}")
}

fn slugs(numbers: impl Iterator<Item = usize>) -> Vec<String> {
    numbers.map(slug).collect()
}

fn import_concepts(t: &TestDatabase, count: usize) {
    let concepts = (1..=count).map(|it| a_concept(&slug(it))).collect();
    import(t, &day_file("2026-12-26", concepts, vec![]));
}

fn digests(t: &TestDatabase) -> SqliteDigestRepository {
    SqliteDigestRepository::new(t.db.clone())
}

fn pick(t: &TestDatabase, day: Date) -> Vec<String> {
    let entries = digests(t).list_or_pick(day, 5).unwrap();
    let positions: Vec<i64> = entries.iter().map(|it| it.position).collect();
    assert_eq!(positions, (1..=entries.len() as i64).collect::<Vec<_>>(), "{day}");
    entries.into_iter().map(|it| it.concept.slug).collect()
}

fn confirm_all(t: &TestDatabase, day: Date) {
    for entry in digests(t).list_or_pick(day, 5).unwrap() {
        digests(t).confirm(day, entry.position).unwrap();
    }
}

#[test]
fn only_candidates_not_shown_before_are_picked_up_to_the_size_by_priority() {
    let cases: [(usize, &[usize]); 5] = [
        (0, &[0]),
        (1, &[1, 0]),
        (5, &[5, 0]),
        (6, &[5, 1, 0]),
        (12, &[5, 5, 2, 0]),
    ];
    for (count, sizes) in cases {
        let t = test_database();
        import_concepts(&t, count);
        let mut day = TODAY;
        let mut shown = 0;
        for size in sizes {
            let expected = slugs(shown + 1..=shown + size);
            assert_eq!(pick(&t, day), expected, "{count} candidates, {day}");
            confirm_all(&t, day);
            shown += size;
            day = day.next_day().unwrap();
        }
    }
}

#[test]
fn a_concept_counts_as_shown_once_its_own_message_is_confirmed() {
    let t = test_database();
    import_concepts(&t, 6);
    assert_eq!(pick(&t, TODAY), slugs(1..=5));
    digests(&t).confirm(TODAY, 2).unwrap();
    digests(&t).confirm(TODAY, 4).unwrap();
    SqliteDailyRunRepository::new(t.db.clone())
        .record_done("digest", TODAY)
        .unwrap();

    let confirmed: Vec<bool> = digests(&t)
        .list_or_pick(TODAY, 5)
        .unwrap()
        .into_iter()
        .map(|it| it.is_confirmed)
        .collect();
    assert_eq!(confirmed, [false, true, false, true, false]);
    assert_eq!(pick(&t, TODAY.next_day().unwrap()), slugs([1, 3, 5, 6].into_iter()));
}

#[test]
fn an_entry_is_found_by_its_day_and_position_with_the_concepts_current_status() {
    let t = test_database();
    import_concepts(&t, 2);
    pick(&t, TODAY);
    SqliteConceptRepository::new(t.db.clone())
        .set_status(&slug(2), ConceptStatus::Kept)
        .unwrap();

    let found = digests(&t).find(TODAY, 2).unwrap().unwrap();
    assert_eq!((found.position, found.is_confirmed), (2, false));
    assert_eq!(
        (found.concept.slug, found.concept.status),
        (slug(2), ConceptStatus::Kept)
    );
    for (day, position) in [(TODAY, 0), (TODAY, 3), (TODAY.previous_day().unwrap(), 1)] {
        assert_eq!(digests(&t).find(day, position).unwrap(), None, "{day} {position}");
    }
}

#[test]
fn the_most_used_candidate_is_picked_first_whatever_day_it_was_imported() {
    let t = test_database();
    import_concepts(&t, 10);
    import(
        &t,
        &day_file(
            "2026-12-27",
            vec![a_concept("zod")],
            vec![mention("zod", "s2", "/split", 5)],
        ),
    );

    let mut expected = vec!["zod".to_string()];
    expected.extend(slugs(1..=4));
    assert_eq!(pick(&t, TODAY), expected);
}

#[test]
fn decided_concepts_are_never_picked() {
    let t = test_database();
    import_concepts(&t, 4);
    let concepts = SqliteConceptRepository::new(t.db.clone());
    for (number, status) in [
        (1, ConceptStatus::Kept),
        (2, ConceptStatus::Skipped),
        (3, ConceptStatus::Known),
    ] {
        concepts.set_status(&slug(number), status).unwrap();
    }

    assert_eq!(pick(&t, TODAY), slugs(4..=4));
}

#[test]
fn a_stored_list_is_reused_that_day_and_does_not_count_as_shown_until_confirmed() {
    let t = test_database();
    import_concepts(&t, 2);
    assert_eq!(pick(&t, TODAY), slugs(1..=2));
    import(
        &t,
        &day_file(
            "2026-12-27",
            vec![a_concept("zod")],
            vec![mention("zod", "s2", "/split", 5)],
        ),
    );

    assert_eq!(pick(&t, TODAY), slugs(1..=2));
    assert_eq!(
        pick(&t, TODAY.next_day().unwrap()),
        vec!["zod", "concept-01", "concept-02"]
    );
}

#[test]
fn a_daily_run_is_remembered_per_job_and_day_and_can_be_recorded_twice() {
    let t = test_database();
    let runs = SqliteDailyRunRepository::new(t.db.clone());
    assert!(!runs.is_done("digest", TODAY).unwrap());

    runs.record_done("digest", TODAY).unwrap();
    runs.record_done("digest", TODAY).unwrap();

    assert!(runs.is_done("digest", TODAY).unwrap());
    assert!(!runs.is_done("cards", TODAY).unwrap());
    assert!(!runs.is_done("digest", TODAY.next_day().unwrap()).unwrap());
}
