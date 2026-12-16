#![allow(dead_code)]

use std::path::PathBuf;
use std::rc::Rc;

use rusqlite::Connection;
use split_core::{Group, GroupId, GroupRepository, Member, MemberId, MemberRepository};
use split_storage::{SqliteGroupRepository, SqliteMemberRepository, connect_database};
use time::OffsetDateTime;

pub struct TestDatabase {
    pub db: Rc<Connection>,
    pub path: PathBuf,
    _dir: tempfile::TempDir,
}

// A real temp-file database migrated through the production path.
pub fn test_database() -> TestDatabase {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("split-test.db");
    let db = connect_database(path.to_str().unwrap()).unwrap();
    TestDatabase { db, path, _dir: dir }
}

pub fn at(text: &str) -> OffsetDateTime {
    split_core::parse_instant(text).unwrap()
}

pub fn seed_group(db: &Rc<Connection>, id: &str) -> GroupId {
    let group = Group {
        id: GroupId::new(id),
        default_currency: "USD".into(),
        created_at: at("2026-08-27T00:00:00Z"),
    };
    SqliteGroupRepository::new(db.clone()).create(&group).unwrap();
    group.id
}

pub fn seed_member(db: &Rc<Connection>, id: &str, name: &str) -> MemberId {
    let member = Member {
        id: MemberId::new(id),
        display_name: name.into(),
    };
    SqliteMemberRepository::new(db.clone()).create(&member).unwrap();
    member.id
}
