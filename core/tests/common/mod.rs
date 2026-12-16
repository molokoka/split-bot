#![allow(dead_code)]

use split_core::{Expense, ExpenseId, ExpenseShare, GroupId, MemberId, Settlement, SettlementId, SplitType};
use time::OffsetDateTime;

pub fn at(text: &str) -> OffsetDateTime {
    split_core::parse_instant(text).unwrap()
}

pub fn id(value: &str) -> MemberId {
    MemberId::new(value)
}

pub fn share(member: &MemberId, cents: i64) -> ExpenseShare {
    ExpenseShare {
        member_id: member.clone(),
        share_amount: cents,
    }
}

pub fn expense(
    expense_id: &str,
    currency: &str,
    amount: i64,
    payer: &MemberId,
    created_at: &str,
    shares: Vec<ExpenseShare>,
) -> Expense {
    Expense {
        id: ExpenseId::new(expense_id),
        group_id: GroupId::new("g1"),
        currency: currency.to_string(),
        description: "dinner".to_string(),
        amount,
        payer_id: payer.clone(),
        split_type: SplitType::Equal,
        created_by: payer.clone(),
        created_at: at(created_at),
        shares,
        deleted_at: None,
    }
}

pub fn settlement(settlement_id: &str, from: &MemberId, to: &MemberId, amount: i64, created_at: &str) -> Settlement {
    Settlement {
        id: SettlementId::new(settlement_id),
        group_id: GroupId::new("g1"),
        currency: "USD".to_string(),
        from_member_id: from.clone(),
        to_member_id: to.clone(),
        amount,
        created_by: from.clone(),
        created_at: at(created_at),
        deleted_at: None,
    }
}
