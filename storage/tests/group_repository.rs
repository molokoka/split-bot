mod common;

use common::*;
use split_core::{Group, GroupId, GroupRepository, Member, MemberId, MemberRepository};
use split_storage::{SqliteGroupRepository, SqliteMemberRepository};

fn group() -> Group {
    Group {
        id: GroupId::new("g1"),
        default_currency: "USD".into(),
        created_at: at("2026-08-27T00:00:00Z"),
    }
}

#[test]
fn creates_and_finds_a_group() {
    let t = test_database();
    let repo = SqliteGroupRepository::new(t.db.clone());

    repo.create(&group()).unwrap();

    assert_eq!(repo.find(&GroupId::new("g1")).unwrap(), Some(group()));
}

#[test]
fn returns_none_for_a_group_that_doesnt_exist() {
    let t = test_database();
    assert_eq!(
        SqliteGroupRepository::new(t.db.clone())
            .find(&GroupId::new("missing"))
            .unwrap(),
        None
    );
}

#[test]
fn adding_a_member_to_a_group_makes_them_findable_via_find_by_group() {
    let t = test_database();
    let groups = SqliteGroupRepository::new(t.db.clone());
    let members = SqliteMemberRepository::new(t.db.clone());
    let alice = Member {
        id: MemberId::new("alice"),
        display_name: "Alice".into(),
    };
    let bob = Member {
        id: MemberId::new("bob"),
        display_name: "Bob".into(),
    };
    groups.create(&group()).unwrap();
    members.create(&alice).unwrap();
    members.create(&bob).unwrap();

    groups.add_member(&group().id, &alice.id).unwrap();

    assert_eq!(members.find_by_group(&group().id).unwrap(), vec![alice]);
}

#[test]
fn update_currency_changes_a_groups_default_currency() {
    let t = test_database();
    let repo = SqliteGroupRepository::new(t.db.clone());
    repo.create(&group()).unwrap();

    repo.update_currency(&GroupId::new("g1"), "EUR").unwrap();

    assert_eq!(
        repo.find(&GroupId::new("g1")).unwrap(),
        Some(Group {
            default_currency: "EUR".into(),
            ..group()
        })
    );
}

#[test]
fn stores_created_at_as_java_instant_text() {
    let t = test_database();
    let repo = SqliteGroupRepository::new(t.db.clone());
    repo.create(&Group {
        created_at: at("2026-12-15T10:00:00.120Z"),
        ..group()
    })
    .unwrap();

    let stored: String =
        t.db.query_row("SELECT created_at FROM group_", [], |row| row.get(0))
            .unwrap();

    assert_eq!(stored, "2026-12-15T10:00:00.120Z");
}
