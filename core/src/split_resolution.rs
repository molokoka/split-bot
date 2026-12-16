use std::fmt;

use indexmap::IndexMap;

use crate::{Cents, ExpenseShare, MemberId, format_cents};

#[derive(Debug, PartialEq, Eq)]
pub struct ExactSplitMismatch {
    // None when nothing was entered: Kotlin's fold from BigDecimal.ZERO then prints a bare "0".
    pub total: Option<Cents>,
    pub amount: Cents,
}

impl fmt::Display for ExactSplitMismatch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let total = self.total.map_or_else(|| "0".to_string(), format_cents);
        write!(
            f,
            "Exact split amounts sum to {total} but expense total is {}",
            format_cents(self.amount)
        )
    }
}

impl std::error::Error for ExactSplitMismatch {}

// Panics when the payer isn't a participant, as Kotlin's getValue throws there.
pub fn resolve_equal_split(amount: Cents, payer_id: &MemberId, participant_ids: &[MemberId]) -> Vec<ExpenseShare> {
    let count = participant_ids.len() as Cents;
    let per_share = amount / count;
    let mut shares: IndexMap<&MemberId, Cents> = participant_ids.iter().map(|it| (it, per_share)).collect();
    let leftover = amount - per_share * count;
    *shares.get_mut(payer_id).expect("payer is a participant") += leftover;
    participant_ids
        .iter()
        .map(|it| ExpenseShare {
            member_id: it.clone(),
            share_amount: shares[it],
        })
        .collect()
}

pub fn resolve_exact_split(
    amount: Cents,
    amounts: &IndexMap<MemberId, Cents>,
) -> Result<Vec<ExpenseShare>, ExactSplitMismatch> {
    let total: Cents = amounts.values().sum();
    if total != amount {
        let total = (!amounts.is_empty()).then_some(total);
        return Err(ExactSplitMismatch { total, amount });
    }
    Ok(amounts
        .iter()
        .map(|(k, v)| ExpenseShare {
            member_id: k.clone(),
            share_amount: *v,
        })
        .collect())
}

pub fn resolve_shares_split(
    amount: Cents,
    payer_id: &MemberId,
    share_counts: &IndexMap<MemberId, i64>,
) -> Vec<ExpenseShare> {
    let total_shares: i64 = share_counts.values().sum();
    let per_unit = amount / total_shares;
    let mut shares: IndexMap<&MemberId, Cents> = share_counts.iter().map(|(k, count)| (k, per_unit * count)).collect();
    let leftover = amount - shares.values().sum::<Cents>();
    *shares.get_mut(payer_id).expect("payer has shares") += leftover;
    share_counts
        .keys()
        .map(|it| ExpenseShare {
            member_id: it.clone(),
            share_amount: shares[it],
        })
        .collect()
}
