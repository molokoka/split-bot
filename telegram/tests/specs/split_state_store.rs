use std::rc::Rc;

use rusqlite::Connection;
use split_core::{Group, GroupId, GroupRepository, Member, MemberId, MemberRepository};
use split_storage::{SqliteGroupRepository, SqliteMemberRepository, SqliteSplitFlowStateRepository, connect_database};
use split_telegram::splitflow::{
    PendingSplit, PendingSplitDraft, SplitDraftField, SplitFlowStage, SplitState, SplitStateStore,
};

use crate::support::{at, test_database};

fn seed_group_and_members(db: &Rc<Connection>) {
    SqliteGroupRepository::new(db.clone())
        .create(&Group {
            id: GroupId::new("g1"),
            default_currency: "USD".into(),
            created_at: at("2026-09-04T00:00:00Z"),
        })
        .unwrap();
    let members = SqliteMemberRepository::new(db.clone());
    members
        .create(&Member {
            id: MemberId::new("alice"),
            display_name: "Alice".into(),
        })
        .unwrap();
    members
        .create(&Member {
            id: MemberId::new("bob"),
            display_name: "Bob".into(),
        })
        .unwrap();
}

fn store(db: &Rc<Connection>) -> SplitStateStore {
    SplitStateStore::new(Rc::new(SqliteSplitFlowStateRepository::new(db.clone())))
}

fn seeded_store() -> SplitStateStore {
    let db = test_database();
    seed_group_and_members(&db);
    store(&db)
}

fn a_flow(prompt_message_id: i64) -> PendingSplit {
    PendingSplit::new(
        MemberId::new("alice"),
        GroupId::new("g1"),
        9000,
        "USD",
        "dinner",
        vec![MemberId::new("alice"), MemberId::new("bob")],
        prompt_message_id,
        SplitFlowStage::ChoosingMode,
    )
}

fn a_draft(prompt_message_id: i64) -> PendingSplitDraft {
    PendingSplitDraft {
        invoker_id: MemberId::new("alice"),
        group_id: GroupId::new("g1"),
        split_type_hint: None,
        description: None,
        amount: None,
        currency: "USD".into(),
        mention_usernames: vec![],
        exact_amounts: None,
        awaiting: SplitDraftField::Description,
        prompt_message_id,
    }
}

fn split(flow: PendingSplit) -> SplitState {
    SplitState::Split(flow)
}

#[test]
fn returns_none_when_theres_no_matching_flow_for_a_chat_message_id() {
    assert_eq!(store(&test_database()).find(-100, 1).unwrap(), None);
}

#[test]
fn returns_the_flow_that_was_set_for_a_chat_found_by_its_own_prompt_message_id() {
    let store = seeded_store();

    store.set(-100, &split(a_flow(1))).unwrap();

    assert_eq!(store.find(-100, 1).unwrap(), Some(split(a_flow(1))));
}

#[test]
fn returns_the_draft_that_was_set_for_a_chat_found_by_its_prompt_message_id() {
    let store = seeded_store();

    store.set(-100, &SplitState::Draft(a_draft(1))).unwrap();

    assert_eq!(store.find(-100, 1).unwrap(), Some(SplitState::Draft(a_draft(1))));
}

#[test]
fn two_flows_with_different_prompt_message_ids_in_the_same_chat_coexist() {
    let store = seeded_store();

    store.set(-100, &split(a_flow(1))).unwrap();
    store.set(-100, &split(a_flow(2))).unwrap();

    assert_eq!(store.find(-100, 1).unwrap(), Some(split(a_flow(1))));
    assert_eq!(store.find(-100, 2).unwrap(), Some(split(a_flow(2))));
    let all = store.list_all(-100).unwrap();
    assert_eq!(all.len(), 2);
    assert!(all.contains(&split(a_flow(1))) && all.contains(&split(a_flow(2))));
}

#[test]
fn setting_a_state_again_with_the_same_prompt_message_id_replaces_it_in_place() {
    let store = seeded_store();
    store.set(-100, &split(a_flow(1))).unwrap();
    let entering = PendingSplit {
        stage: SplitFlowStage::EnteringAmounts,
        ..a_flow(1)
    };

    store.set(-100, &split(entering.clone())).unwrap();

    assert_eq!(store.list_all(-100).unwrap(), vec![split(entering)]);
}

#[test]
fn clearing_one_flow_removes_only_that_flow_not_others_in_the_same_chat() {
    let store = seeded_store();
    store.set(-100, &split(a_flow(1))).unwrap();
    store.set(-100, &split(a_flow(2))).unwrap();

    store.clear(-100, &split(a_flow(1))).unwrap();

    assert_eq!(store.find(-100, 1).unwrap(), None);
    assert_eq!(store.find(-100, 2).unwrap(), Some(split(a_flow(2))));
}

#[test]
fn states_for_different_chats_dont_interfere() {
    let store = seeded_store();
    store.set(-100, &split(a_flow(1))).unwrap();
    store.set(-200, &split(a_flow(1))).unwrap();

    assert_eq!(store.list_all(-100).unwrap(), vec![split(a_flow(1))]);
    assert_eq!(store.list_all(-200).unwrap(), vec![split(a_flow(1))]);
}

#[test]
fn list_open_splits_returns_only_entering_amounts_flows_for_the_group() {
    let store = seeded_store();
    let entering = PendingSplit {
        stage: SplitFlowStage::EnteringAmounts,
        ..a_flow(1)
    };
    store.set(-100, &split(entering.clone())).unwrap();
    store.set(-100, &split(a_flow(2))).unwrap();

    assert_eq!(store.list_open_splits(&GroupId::new("g1")).unwrap(), vec![entering]);
}

#[test]
fn a_flow_set_before_a_restart_is_still_found_after_reconnecting_to_the_same_database_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("split-restart-test.db");
    let path = path.to_str().unwrap();
    let db1 = connect_database(path).unwrap();
    seed_group_and_members(&db1);
    store(&db1).set(-100, &split(a_flow(1))).unwrap();

    // A fresh connection to the same file stands in for the bot process restarting.
    let db2 = connect_database(path).unwrap();
    assert_eq!(store(&db2).find(-100, 1).unwrap(), Some(split(a_flow(1))));
}

#[test]
fn a_draft_keeps_every_field_through_a_round_trip() {
    let store = seeded_store();
    let draft = PendingSplitDraft {
        split_type_hint: Some(split_core::SplitType::Exact),
        description: Some("dinner".into()),
        amount: Some(9000),
        currency: "EUR".into(),
        mention_usernames: vec!["bobby".into()],
        exact_amounts: Some(vec![4000]),
        awaiting: SplitDraftField::Participants,
        ..a_draft(3)
    };

    store.set(-100, &SplitState::Draft(draft.clone())).unwrap();

    assert_eq!(store.find(-100, 3).unwrap(), Some(SplitState::Draft(draft)));
}
