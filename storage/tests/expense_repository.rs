mod common;

use common::*;
use split_core::{Expense, ExpenseId, ExpenseRepository, ExpenseShare, GroupId, MemberId, SplitType};
use split_storage::SqliteExpenseRepository;

fn seeded() -> TestDatabase {
    let t = test_database();
    seed_group(&t.db, "g1");
    seed_member(&t.db, "alice", "Alice");
    seed_member(&t.db, "bob", "Bob");
    seed_member(&t.db, "carol", "Carol");
    t
}

fn share(member: &str, cents: i64) -> ExpenseShare {
    ExpenseShare {
        member_id: MemberId::new(member),
        share_amount: cents,
    }
}

fn dinner() -> Expense {
    Expense {
        id: ExpenseId::new("e1"),
        group_id: GroupId::new("g1"),
        currency: "USD".into(),
        description: "dinner".into(),
        amount: 9000,
        payer_id: MemberId::new("alice"),
        split_type: SplitType::Equal,
        created_by: MemberId::new("alice"),
        created_at: at("2026-08-27T00:00:00Z"),
        shares: vec![share("alice", 3000), share("bob", 3000), share("carol", 3000)],
        deleted_at: None,
    }
}

#[test]
fn creates_an_expense_with_its_shares_in_one_transaction_and_finds_it_back() {
    let t = seeded();
    let repo = SqliteExpenseRepository::new(t.db.clone());

    repo.create(&dinner()).unwrap();

    assert_eq!(repo.find(&dinner().id).unwrap(), Some(dinner()));
}

#[test]
fn returns_none_for_an_expense_that_doesnt_exist() {
    let t = seeded();
    assert_eq!(
        SqliteExpenseRepository::new(t.db.clone())
            .find(&ExpenseId::new("missing"))
            .unwrap(),
        None
    );
}

#[test]
fn list_active_returns_expenses_for_the_group_excluding_soft_deleted_ones() {
    let t = seeded();
    let repo = SqliteExpenseRepository::new(t.db.clone());
    let deleted = Expense {
        id: ExpenseId::new("e2"),
        description: "coffee".into(),
        deleted_at: Some(at("2026-08-27T01:00:00Z")),
        ..dinner()
    };
    repo.create(&dinner()).unwrap();
    repo.create(&deleted).unwrap();

    assert_eq!(repo.list_active(&GroupId::new("g1")).unwrap(), vec![dinner()]);
}

#[test]
fn list_active_returns_expenses_regardless_of_currency() {
    let t = seeded();
    let repo = SqliteExpenseRepository::new(t.db.clone());
    let eur = Expense {
        id: ExpenseId::new("e2"),
        description: "hotel".into(),
        currency: "EUR".into(),
        ..dinner()
    };
    repo.create(&dinner()).unwrap();
    repo.create(&eur).unwrap();

    let listed = repo.list_active(&GroupId::new("g1")).unwrap();

    assert_eq!(listed.len(), 2);
    assert!(listed.contains(&dinner()) && listed.contains(&eur));
}

#[test]
fn soft_delete_sets_deleted_at_so_the_expense_no_longer_appears_in_list_active() {
    let t = seeded();
    let repo = SqliteExpenseRepository::new(t.db.clone());
    repo.create(&dinner()).unwrap();

    repo.soft_delete(&dinner().id, at("2026-08-27T01:00:00Z")).unwrap();

    assert_eq!(repo.list_active(&GroupId::new("g1")).unwrap(), vec![]);
    assert_eq!(
        repo.find(&dinner().id).unwrap().unwrap().deleted_at,
        Some(at("2026-08-27T01:00:00Z"))
    );
}

#[test]
fn shares_come_back_ordered_by_member_id() {
    let t = seeded();
    let repo = SqliteExpenseRepository::new(t.db.clone());
    let expense = Expense {
        shares: vec![share("carol", 3000), share("alice", 3000), share("bob", 3000)],
        ..dinner()
    };
    repo.create(&expense).unwrap();

    let ids: Vec<String> = repo
        .find(&expense.id)
        .unwrap()
        .unwrap()
        .shares
        .iter()
        .map(|it| it.member_id.value().to_string())
        .collect();

    assert_eq!(ids, vec!["alice", "bob", "carol"]);
}

#[test]
fn a_failing_share_insert_rolls_back_the_expense() {
    let t = seeded();
    let repo = SqliteExpenseRepository::new(t.db.clone());
    let broken = Expense {
        shares: vec![share("alice", 3000), share("nobody", 6000)],
        ..dinner()
    };

    assert!(repo.create(&broken).is_err());
    assert_eq!(repo.find(&broken.id).unwrap(), None);
}
