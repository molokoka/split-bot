use indexmap::IndexMap;

use crate::{Cents, Expense, MemberId, Settlement};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DebtPayment {
    pub from: MemberId,
    pub to: MemberId,
    pub amount: Cents,
}

pub(crate) fn add(balances: &mut IndexMap<MemberId, Cents>, member_id: &MemberId, delta: Cents) {
    let balance = balances.entry(member_id.clone()).or_insert(0);
    *balance += delta;
}

pub fn compute_balances(currency: &str, expenses: &[Expense], settlements: &[Settlement]) -> IndexMap<MemberId, Cents> {
    let mut balances = IndexMap::new();
    for expense in expenses
        .iter()
        .filter(|it| it.currency == currency && it.deleted_at.is_none())
    {
        add(&mut balances, &expense.payer_id, expense.amount);
        for share in &expense.shares {
            add(&mut balances, &share.member_id, -share.share_amount);
        }
    }
    for settlement in settlements
        .iter()
        .filter(|it| it.currency == currency && it.deleted_at.is_none())
    {
        add(&mut balances, &settlement.from_member_id, settlement.amount);
        add(&mut balances, &settlement.to_member_id, -settlement.amount);
    }
    balances
}

pub fn distinct_currencies(expenses: &[Expense], settlements: &[Settlement]) -> Vec<String> {
    let mut currencies: Vec<String> = Vec::new();
    let all = expenses
        .iter()
        .map(|it| &it.currency)
        .chain(settlements.iter().map(|it| &it.currency));
    for currency in all {
        if !currencies.contains(currency) {
            currencies.push(currency.clone());
        }
    }
    currencies
}

pub fn simplify_debts(balances: &IndexMap<MemberId, Cents>) -> Vec<DebtPayment> {
    let mut debtors: Vec<(MemberId, Cents)> = balances
        .iter()
        .filter(|(_, v)| **v < 0)
        .map(|(k, v)| (k.clone(), *v))
        .collect();
    debtors.sort_by_key(|(_, v)| *v);
    let mut debtors: std::collections::VecDeque<(MemberId, Cents)> =
        debtors.into_iter().map(|(k, v)| (k, -v)).collect();

    let mut creditors: Vec<(MemberId, Cents)> = balances
        .iter()
        .filter(|(_, v)| **v > 0)
        .map(|(k, v)| (k.clone(), *v))
        .collect();
    creditors.sort_by_key(|(_, v)| std::cmp::Reverse(*v));
    let mut creditors: std::collections::VecDeque<(MemberId, Cents)> = creditors.into();

    let mut payments = Vec::new();
    while let (Some((debtor_id, debt)), Some((creditor_id, credit))) = (debtors.pop_front(), creditors.pop_front()) {
        let transfer = debt.min(credit);
        payments.push(DebtPayment {
            from: debtor_id.clone(),
            to: creditor_id.clone(),
            amount: transfer,
        });
        if debt - transfer > 0 {
            debtors.push_front((debtor_id, debt - transfer));
        }
        if credit - transfer > 0 {
            creditors.push_front((creditor_id, credit - transfer));
        }
    }
    payments
}
