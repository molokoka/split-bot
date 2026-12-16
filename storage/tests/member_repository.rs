mod common;

use common::*;
use split_core::{GroupRepository, Member, MemberId, MemberRepository};
use split_storage::{SqliteGroupRepository, SqliteMemberRepository};

#[test]
fn creates_and_finds_a_member() {
    let t = test_database();
    let repo = SqliteMemberRepository::new(t.db.clone());
    let member = Member {
        id: MemberId::new("alice"),
        display_name: "Alice".into(),
    };

    repo.create(&member).unwrap();

    assert_eq!(repo.find(&MemberId::new("alice")).unwrap(), Some(member));
}

#[test]
fn returns_none_for_a_member_that_doesnt_exist() {
    let t = test_database();
    assert_eq!(
        SqliteMemberRepository::new(t.db.clone())
            .find(&MemberId::new("missing"))
            .unwrap(),
        None
    );
}

#[test]
fn find_by_group_returns_an_empty_list_when_no_members_are_in_the_group() {
    let t = test_database();
    let group = seed_group(&t.db, "g1");

    assert_eq!(
        SqliteMemberRepository::new(t.db.clone()).find_by_group(&group).unwrap(),
        vec![]
    );
}

#[test]
fn find_by_group_lists_members_in_the_order_sqlite_returns_them_by_member_id() {
    let t = test_database();
    let group = seed_group(&t.db, "g1");
    let groups = SqliteGroupRepository::new(t.db.clone());
    for (id, name) in [("c-id", "Carol"), ("a-id", "Alice"), ("b-id", "Bob")] {
        groups.add_member(&group, &seed_member(&t.db, id, name)).unwrap();
    }

    let names: Vec<String> = SqliteMemberRepository::new(t.db.clone())
        .find_by_group(&group)
        .unwrap()
        .into_iter()
        .map(|it| it.display_name)
        .collect();

    assert_eq!(names, vec!["Alice", "Bob", "Carol"]);
}
