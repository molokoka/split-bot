use indexmap::IndexMap;
use time::OffsetDateTime;

use crate::balances::add;
use crate::{Cents, Expense, MemberId, Settlement, distinct_currencies};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BalanceHistoryEvent {
    Expense {
        expense: Expense,
        balances_after: IndexMap<MemberId, Cents>,
    },
    Settlement {
        settlement: Settlement,
        balances_after: IndexMap<MemberId, Cents>,
    },
}

impl BalanceHistoryEvent {
    pub fn created_at(&self) -> OffsetDateTime {
        match self {
            BalanceHistoryEvent::Expense { expense, .. } => expense.created_at,
            BalanceHistoryEvent::Settlement { settlement, .. } => settlement.created_at,
        }
    }

    pub fn currency(&self) -> &str {
        match self {
            BalanceHistoryEvent::Expense { expense, .. } => &expense.currency,
            BalanceHistoryEvent::Settlement { settlement, .. } => &settlement.currency,
        }
    }

    pub fn balances_after(&self) -> &IndexMap<MemberId, Cents> {
        match self {
            BalanceHistoryEvent::Expense { balances_after, .. } => balances_after,
            BalanceHistoryEvent::Settlement { balances_after, .. } => balances_after,
        }
    }
}

pub fn compute_balance_history_all(expenses: &[Expense], settlements: &[Settlement]) -> Vec<BalanceHistoryEvent> {
    let mut events: Vec<BalanceHistoryEvent> = distinct_currencies(expenses, settlements)
        .iter()
        .flat_map(|currency| compute_balance_history(currency, expenses, settlements))
        .collect();
    events.sort_by_key(|it| it.created_at());
    events
}

enum RawEvent<'a> {
    Expense(&'a Expense),
    Settlement(&'a Settlement),
}

impl RawEvent<'_> {
    fn created_at(&self) -> OffsetDateTime {
        match self {
            RawEvent::Expense(expense) => expense.created_at,
            RawEvent::Settlement(settlement) => settlement.created_at,
        }
    }
}

pub fn compute_balance_history(
    currency: &str,
    expenses: &[Expense],
    settlements: &[Settlement],
) -> Vec<BalanceHistoryEvent> {
    let mut events: Vec<RawEvent> = expenses
        .iter()
        .filter(|it| it.currency == currency && it.deleted_at.is_none())
        .map(RawEvent::Expense)
        .chain(
            settlements
                .iter()
                .filter(|it| it.currency == currency && it.deleted_at.is_none())
                .map(RawEvent::Settlement),
        )
        .collect();
    events.sort_by_key(|it| it.created_at());

    let mut balances = IndexMap::new();
    events
        .into_iter()
        .map(|event| match event {
            RawEvent::Expense(expense) => {
                add(&mut balances, &expense.payer_id, expense.amount);
                for share in &expense.shares {
                    add(&mut balances, &share.member_id, -share.share_amount);
                }
                BalanceHistoryEvent::Expense {
                    expense: expense.clone(),
                    balances_after: balances.clone(),
                }
            }
            RawEvent::Settlement(settlement) => {
                add(&mut balances, &settlement.from_member_id, settlement.amount);
                add(&mut balances, &settlement.to_member_id, -settlement.amount);
                BalanceHistoryEvent::Settlement {
                    settlement: settlement.clone(),
                    balances_after: balances.clone(),
                }
            }
        })
        .collect()
}
