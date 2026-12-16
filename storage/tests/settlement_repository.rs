mod common;

use common::*;
use split_core::{GroupId, MemberId, Settlement, SettlementId, SettlementRepository};
use split_storage::SqliteSettlementRepository;

fn seeded() -> TestDatabase {
    let t = test_database();
    seed_group(&t.db, "g1");
    seed_member(&t.db, "alice", "Alice");
    seed_member(&t.db, "bob", "Bob");
    t
}

fn paid(amount: i64) -> Settlement {
    Settlement {
        id: SettlementId::new("s1"),
        group_id: GroupId::new("g1"),
        currency: "USD".into(),
        from_member_id: MemberId::new("bob"),
        to_member_id: MemberId::new("alice"),
        amount,
        created_by: MemberId::new("bob"),
        created_at: at("2026-08-27T00:00:00Z"),
        deleted_at: None,
    }
}

#[test]
fn creates_a_settlement_and_lists_it_as_active() {
    let t = seeded();
    let repo = SqliteSettlementRepository::new(t.db.clone());

    repo.create(&paid(2000)).unwrap();

    assert_eq!(repo.list_active(&GroupId::new("g1")).unwrap(), vec![paid(2000)]);
}

#[test]
fn excludes_soft_deleted_settlements_from_list_active() {
    let t = seeded();
    let repo = SqliteSettlementRepository::new(t.db.clone());
    repo.create(&paid(2000)).unwrap();

    repo.soft_delete(&paid(2000).id, at("2026-08-27T01:00:00Z")).unwrap();

    assert_eq!(repo.list_active(&GroupId::new("g1")).unwrap(), vec![]);
}

#[test]
fn includes_settlements_regardless_of_currency() {
    let t = seeded();
    let repo = SqliteSettlementRepository::new(t.db.clone());
    let eur = Settlement {
        currency: "EUR".into(),
        ..paid(2000)
    };
    repo.create(&eur).unwrap();

    assert_eq!(repo.list_active(&GroupId::new("g1")).unwrap(), vec![eur]);
}

#[test]
fn round_trips_an_amount_with_cents_through_the_integer_cents_encoding() {
    let t = seeded();
    let repo = SqliteSettlementRepository::new(t.db.clone());

    repo.create(&paid(1999)).unwrap();

    assert_eq!(repo.list_active(&GroupId::new("g1")).unwrap()[0].amount, 1999);
}
