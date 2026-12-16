mod common;

use common::*;
use indexmap::IndexMap;
use split_core::{GroupId, MemberId, PlatformDirectory};
use split_storage::SqlitePlatformDirectory;

#[test]
fn links_and_finds_a_member_by_platform_identity() {
    let t = test_database();
    seed_member(&t.db, "alice", "Alice");
    let directory = SqlitePlatformDirectory::new(t.db.clone());

    directory
        .link_member("telegram", "123456", &MemberId::new("alice"))
        .unwrap();

    assert_eq!(
        directory.find_member("telegram", "123456").unwrap(),
        Some(MemberId::new("alice"))
    );
}

#[test]
fn returns_none_for_an_unknown_platform_identity() {
    let t = test_database();
    assert_eq!(
        SqlitePlatformDirectory::new(t.db.clone())
            .find_member("telegram", "unknown")
            .unwrap(),
        None
    );
}

#[test]
fn links_and_finds_a_group_by_platform_chat_id() {
    let t = test_database();
    seed_group(&t.db, "g1");
    let directory = SqlitePlatformDirectory::new(t.db.clone());

    directory
        .link_group("telegram", "-100999", &GroupId::new("g1"))
        .unwrap();

    assert_eq!(
        directory.find_group("telegram", "-100999").unwrap(),
        Some(GroupId::new("g1"))
    );
}

#[test]
fn returns_none_for_an_unknown_platform_chat_id() {
    let t = test_database();
    assert_eq!(
        SqlitePlatformDirectory::new(t.db.clone())
            .find_group("telegram", "unknown")
            .unwrap(),
        None
    );
}

#[test]
fn finds_a_member_by_username_after_its_been_set() {
    let t = test_database();
    seed_member(&t.db, "alice", "Alice");
    let directory = SqlitePlatformDirectory::new(t.db.clone());
    directory
        .link_member("telegram", "123456", &MemberId::new("alice"))
        .unwrap();

    directory.set_username("telegram", "123456", "alice_w").unwrap();

    assert_eq!(
        directory.find_member_by_username("telegram", "alice_w").unwrap(),
        Some(MemberId::new("alice"))
    );
}

#[test]
fn returns_none_for_an_unknown_username() {
    let t = test_database();
    assert_eq!(
        SqlitePlatformDirectory::new(t.db.clone())
            .find_member_by_username("telegram", "nobody")
            .unwrap(),
        None
    );
}

#[test]
fn a_username_held_by_two_identities_matches_nobody() {
    let t = test_database();
    seed_member(&t.db, "alice", "Alice");
    seed_member(&t.db, "bob", "Bob");
    let directory = SqlitePlatformDirectory::new(t.db.clone());
    directory.link_member("telegram", "1", &MemberId::new("alice")).unwrap();
    directory.link_member("telegram", "2", &MemberId::new("bob")).unwrap();
    directory.set_username("telegram", "1", "shared").unwrap();
    directory.set_username("telegram", "2", "shared").unwrap();

    assert_eq!(directory.find_member_by_username("telegram", "shared").unwrap(), None);
}

#[test]
fn find_usernames_returns_only_members_with_a_linked_non_null_username() {
    let t = test_database();
    for (id, name) in [("alice", "Alice"), ("bob", "Bob"), ("carol", "Carol")] {
        seed_member(&t.db, id, name);
    }
    let directory = SqlitePlatformDirectory::new(t.db.clone());
    directory.link_member("telegram", "1", &MemberId::new("alice")).unwrap();
    directory.set_username("telegram", "1", "alice_w").unwrap();
    directory.link_member("telegram", "2", &MemberId::new("bob")).unwrap();

    let usernames = directory
        .find_usernames(
            "telegram",
            &[MemberId::new("alice"), MemberId::new("bob"), MemberId::new("carol")],
        )
        .unwrap();

    assert_eq!(
        usernames,
        IndexMap::from([(MemberId::new("alice"), "alice_w".to_string())])
    );
}

#[test]
fn find_usernames_returns_an_empty_map_for_an_empty_member_list() {
    let t = test_database();
    assert!(
        SqlitePlatformDirectory::new(t.db.clone())
            .find_usernames("telegram", &[])
            .unwrap()
            .is_empty()
    );
}
