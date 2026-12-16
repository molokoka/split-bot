use std::rc::Rc;

use split_core::{Member, MemberRepository, PlatformDirectory};
use split_storage::{SqliteGroupRepository, SqliteMemberRepository, SqlitePlatformDirectory};
use split_telegram::identity::{IdentityResolver, IdentityResolving};

use crate::support::test_database;

struct Setup {
    directory: Rc<SqlitePlatformDirectory>,
    members: Rc<SqliteMemberRepository>,
    resolver: IdentityResolver,
}

fn setup() -> Setup {
    let db = test_database();
    let directory = Rc::new(SqlitePlatformDirectory::new(db.clone()));
    let members = Rc::new(SqliteMemberRepository::new(db.clone()));
    let resolver = IdentityResolver::new(
        directory.clone(),
        members.clone(),
        Rc::new(SqliteGroupRepository::new(db)),
    );
    Setup {
        directory,
        members,
        resolver,
    }
}

#[test]
fn creates_a_new_member_on_first_sight_and_reuses_it_afterwards() {
    let resolver = setup().resolver;

    let first = resolver.resolve_member("123", Some("alice_w"), "Alice").unwrap();
    let second = resolver.resolve_member("123", Some("alice_w"), "Alice").unwrap();

    assert_eq!(first, second);
}

#[test]
fn records_the_username_so_it_can_be_looked_up_later() {
    let setup = setup();

    let member_id = setup.resolver.resolve_member("123", Some("alice_w"), "Alice").unwrap();

    assert_eq!(
        setup.directory.find_member_by_username("telegram", "alice_w").unwrap(),
        Some(member_id)
    );
}

#[test]
fn creates_a_new_group_on_first_sight_and_reuses_it_afterwards() {
    let resolver = setup().resolver;

    let first = resolver.resolve_group("-100001").unwrap();
    let second = resolver.resolve_group("-100001").unwrap();

    assert_eq!(first, second);
}

#[test]
fn ensure_group_membership_adds_a_member_to_the_group_only_once() {
    let setup = setup();
    let member_id = setup.resolver.resolve_member("123", Some("alice_w"), "Alice").unwrap();
    let group_id = setup.resolver.resolve_group("-100001").unwrap();

    setup.resolver.ensure_group_membership(&group_id, &member_id).unwrap();
    setup.resolver.ensure_group_membership(&group_id, &member_id).unwrap();

    assert_eq!(
        setup.members.find_by_group(&group_id).unwrap(),
        vec![Member {
            id: member_id,
            display_name: "Alice".into()
        }]
    );
}
