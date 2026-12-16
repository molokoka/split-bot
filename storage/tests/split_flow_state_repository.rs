mod common;

use common::*;
use indexmap::IndexMap;
use split_core::{GroupId, MemberId};
use split_storage::{SplitFlowStateRepository, SplitFlowStateRow, SplitFlowStateType, SqliteSplitFlowStateRepository};

fn seeded() -> TestDatabase {
    let t = test_database();
    seed_group(&t.db, "g1");
    seed_group(&t.db, "g2");
    seed_member(&t.db, "alice", "Alice");
    seed_member(&t.db, "bob", "Bob");
    t
}

fn alice() -> MemberId {
    MemberId::new("alice")
}

fn bob() -> MemberId {
    MemberId::new("bob")
}

fn a_split_row(chat_id: i64, prompt_message_id: i64) -> SplitFlowStateRow {
    SplitFlowStateRow {
        chat_id,
        group_id: GroupId::new("g1"),
        state_type: SplitFlowStateType::Split,
        invoker_id: alice(),
        prompt_message_id,
        description: Some("dinner".into()),
        amount: Some(9000),
        currency: Some("USD".into()),
        stage: Some("ENTERING_AMOUNTS".into()),
        participant_ids: Some(vec![alice(), bob()]),
        amounts_entered: Some(IndexMap::from([(alice(), 5000)])),
        actions_message_id: Some(2),
        pending_participant_id: Some(bob()),
        pending_prompt_message_id: Some(3),
        pending_is_auto_advance: Some(true),
        ..SplitFlowStateRow::new(
            chat_id,
            GroupId::new("g1"),
            SplitFlowStateType::Split,
            alice(),
            prompt_message_id,
        )
    }
}

fn a_draft_row(prompt_message_id: i64) -> SplitFlowStateRow {
    SplitFlowStateRow {
        currency: Some("USD".into()),
        awaiting: Some("DESCRIPTION".into()),
        mention_usernames: Some(vec![]),
        ..SplitFlowStateRow::new(
            -100,
            GroupId::new("g1"),
            SplitFlowStateType::Draft,
            alice(),
            prompt_message_id,
        )
    }
}

#[test]
fn writes_a_split_row_and_reads_it_back_exactly_via_either_its_prompt_or_its_pending_prompt_message_id() {
    let t = seeded();
    let repo = SqliteSplitFlowStateRepository::new(t.db.clone());

    repo.upsert(&a_split_row(-100, 1)).unwrap();

    assert_eq!(
        repo.find_by_chat_and_message(-100, 1).unwrap(),
        Some(a_split_row(-100, 1))
    );
    assert_eq!(
        repo.find_by_chat_and_message(-100, 3).unwrap(),
        Some(a_split_row(-100, 1))
    );
    assert_eq!(
        repo.find_by_chat_and_message(-100, 2).unwrap(),
        Some(a_split_row(-100, 1))
    );
}

#[test]
fn writes_a_draft_row_and_reads_it_back_exactly() {
    let t = seeded();
    let repo = SqliteSplitFlowStateRepository::new(t.db.clone());

    repo.upsert(&a_draft_row(1)).unwrap();

    assert_eq!(repo.find_by_chat_and_message(-100, 1).unwrap(), Some(a_draft_row(1)));
}

#[test]
fn returns_none_for_a_chat_message_id_pair_that_matches_nothing() {
    let t = seeded();
    assert_eq!(
        SqliteSplitFlowStateRepository::new(t.db.clone())
            .find_by_chat_and_message(-100, 999)
            .unwrap(),
        None
    );
}

#[test]
fn upserting_a_second_time_with_the_same_chat_and_prompt_replaces_the_row_rather_than_adding_one() {
    let t = seeded();
    let repo = SqliteSplitFlowStateRepository::new(t.db.clone());
    repo.upsert(&a_split_row(-100, 1)).unwrap();
    let updated = SplitFlowStateRow {
        amounts_entered: Some(IndexMap::from([(alice(), 5000), (bob(), 4000)])),
        ..a_split_row(-100, 1)
    };

    repo.upsert(&updated).unwrap();

    assert_eq!(repo.list_by_chat(-100).unwrap(), vec![updated]);
}

#[test]
fn two_rows_with_different_prompt_message_ids_in_the_same_chat_coexist() {
    let t = seeded();
    let repo = SqliteSplitFlowStateRepository::new(t.db.clone());
    let dinner = a_split_row(-100, 1);
    let drinks = SplitFlowStateRow {
        description: Some("drinks".into()),
        ..a_split_row(-100, 10)
    };

    repo.upsert(&dinner).unwrap();
    repo.upsert(&drinks).unwrap();

    assert_eq!(repo.list_by_chat(-100).unwrap(), vec![dinner, drinks]);
}

#[test]
fn list_by_chat_is_scoped_to_one_chat() {
    let t = seeded();
    let repo = SqliteSplitFlowStateRepository::new(t.db.clone());
    repo.upsert(&a_split_row(-100, 1)).unwrap();
    repo.upsert(&a_split_row(-200, 1)).unwrap();

    assert_eq!(repo.list_by_chat(-100).unwrap(), vec![a_split_row(-100, 1)]);
}

#[test]
fn delete_removes_only_the_matching_row() {
    let t = seeded();
    let repo = SqliteSplitFlowStateRepository::new(t.db.clone());
    repo.upsert(&a_split_row(-100, 1)).unwrap();
    repo.upsert(&a_split_row(-100, 2)).unwrap();

    repo.delete(-100, 1).unwrap();

    assert_eq!(repo.list_by_chat(-100).unwrap(), vec![a_split_row(-100, 2)]);
}

#[test]
fn list_splits_by_group_returns_split_rows_for_the_group_excluding_draft_rows_and_other_groups() {
    let t = seeded();
    let repo = SqliteSplitFlowStateRepository::new(t.db.clone());
    repo.upsert(&a_split_row(-100, 1)).unwrap();
    repo.upsert(&a_draft_row(2)).unwrap();
    repo.upsert(&SplitFlowStateRow {
        group_id: GroupId::new("g2"),
        ..a_split_row(-999, 3)
    })
    .unwrap();

    assert_eq!(
        repo.list_splits_by_group(&GroupId::new("g1")).unwrap(),
        vec![a_split_row(-100, 1)]
    );
}

#[test]
fn a_message_id_matching_two_rows_finds_nothing() {
    let t = seeded();
    let repo = SqliteSplitFlowStateRepository::new(t.db.clone());
    repo.upsert(&a_split_row(-100, 1)).unwrap();
    repo.upsert(&SplitFlowStateRow {
        pending_prompt_message_id: Some(1),
        ..a_split_row(-100, 5)
    })
    .unwrap();

    assert_eq!(repo.find_by_chat_and_message(-100, 1).unwrap(), None);
}
