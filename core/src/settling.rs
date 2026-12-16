use time::OffsetDateTime;

use crate::{Cents, Expense, GroupId, MemberId, Settlement, SettlementId};

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum SettlementError {
    #[error("Settlement amount must be positive, was {}", crate::format_cents(*.0))]
    NotPositive(Cents),
    #[error("Cannot settle with yourself")]
    WithSelf,
}

#[allow(clippy::too_many_arguments)]
pub fn create_settlement(
    id: SettlementId,
    group_id: GroupId,
    currency: String,
    from: MemberId,
    to: MemberId,
    amount: Cents,
    created_by: MemberId,
    created_at: OffsetDateTime,
) -> Result<Settlement, SettlementError> {
    if amount <= 0 {
        return Err(SettlementError::NotPositive(amount));
    }
    if from == to {
        return Err(SettlementError::WithSelf);
    }
    Ok(Settlement {
        id,
        group_id,
        currency,
        from_member_id: from,
        to_member_id: to,
        amount,
        created_by,
        created_at,
        deleted_at: None,
    })
}

pub fn can_delete_expense(expense: &Expense, requester_id: &MemberId, requester_is_group_admin: bool) -> bool {
    *requester_id == expense.payer_id || requester_is_group_admin
}

pub fn can_delete_settlement(settlement: &Settlement, requester_id: &MemberId, requester_is_group_admin: bool) -> bool {
    *requester_id == settlement.created_by || requester_is_group_admin
}
