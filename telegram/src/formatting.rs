use std::collections::HashMap;

use indexmap::IndexMap;
use split_core::{
    BalanceHistoryEvent, Cents, DebtPayment, Expense, Member, MemberId, Settlement, SplitType, format_cents,
    instant_to_string, simplify_debts,
};
use time::OffsetDateTime;

use crate::api::{InputRichMessage, RichBlockTableCell};
use crate::text::{kt_cmp, kt_take};

pub type Usernames = IndexMap<MemberId, String>;

pub type NameOf<'a> = HashMap<&'a MemberId, &'a Member>;

pub fn name_of(members: &[Member]) -> NameOf<'_> {
    members.iter().map(|it| (&it.id, it)).collect()
}

// Kotlin's Map.getValue, whose failure the poll loop logs and skips like any other error.
pub fn member<'a>(name_of: &NameOf<'a>, id: &MemberId) -> &'a Member {
    name_of
        .get(id)
        .copied()
        .unwrap_or_else(|| panic!("Key {id:?} is missing in the map."))
}

pub fn format_amount(amount: Cents, currency: &str) -> String {
    format!("{} {currency}", format_cents(amount))
}

pub fn format_date(instant: OffsetDateTime) -> String {
    kt_take(&instant_to_string(instant), 10).to_string()
}

// Every sendMessage uses parse_mode HTML, so user-controlled text must be escaped before it goes in.
pub fn escape_html(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

// A Telegram username is letters, digits and underscores only, so the @username needs no escaping.
pub fn mention_name(member: &Member, usernames: &Usernames) -> String {
    match usernames.get(&member.id) {
        Some(username) => format!("@{username}"),
        None => escape_html(&member.display_name),
    }
}

// Rich message text is literal, so unlike mention_name this must not escape.
pub fn plain_name(member: &Member, usernames: &Usernames) -> String {
    match usernames.get(&member.id) {
        Some(username) => format!("@{username}"),
        None => member.display_name.clone(),
    }
}

fn split_type_label(split_type: SplitType) -> &'static str {
    match split_type {
        SplitType::Equal => "equally",
        SplitType::Exact => "by exact amounts",
        SplitType::Shares => "by shares",
    }
}

fn sorted_by_display_name<'a, T>(
    items: impl Iterator<Item = &'a T>,
    id: impl Fn(&T) -> &MemberId,
    name_of: &NameOf,
) -> Vec<&'a T>
where
    T: 'a,
{
    let mut sorted: Vec<&T> = items.collect();
    sorted.sort_by(|a, b| {
        kt_cmp(
            &member(name_of, id(a)).display_name,
            &member(name_of, id(b)).display_name,
        )
    });
    sorted
}

pub fn format_expense_confirmation(expense: &Expense, members: &[Member], usernames: &Usernames) -> String {
    let name_of = name_of(members);
    let payer_id = &expense.payer_id;
    let payer_name = mention_name(member(&name_of, payer_id), usernames);
    let base = format!(
        "{payer_name} paid {} for <b>{}</b>",
        format_amount(expense.amount, &expense.currency),
        escape_html(&expense.description)
    );

    let payer_share = expense.shares.iter().find(|it| it.member_id == *payer_id);
    // Sorted by name, not storage order, so the same expense always reads the same; the payer goes first.
    let other_shares = sorted_by_display_name(
        expense.shares.iter().filter(|it| it.member_id != *payer_id),
        |it| &it.member_id,
        &name_of,
    );
    if other_shares.is_empty() {
        return format!("Expense added:\n\n{base}");
    }
    let participants = payer_share
        .into_iter()
        .chain(other_shares)
        .map(|share| {
            format!(
                "{} ({})",
                mention_name(member(&name_of, &share.member_id), usernames),
                format_cents(share.share_amount)
            )
        })
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "Expense added:\n\n{base}, split {}: {participants}",
        split_type_label(expense.split_type)
    )
}

pub fn build_expense_list_message(expenses: &[Expense], members: &[Member], usernames: &Usernames) -> InputRichMessage {
    if expenses.is_empty() {
        return InputRichMessage::paragraph("No expenses yet — use /split to log one.");
    }
    let name_of = name_of(members);
    let mut cells = vec![vec![
        RichBlockTableCell::header("Expense"),
        RichBlockTableCell::header("Split"),
    ]];
    cells.extend(expenses.iter().map(|it| expense_row(it, &name_of, usernames)));
    InputRichMessage::table(cells, Some("Last 10 expenses:"))
}

// Not formatExpenseConfirmation's wording: this audit view needs the date and each person's actual share.
fn expense_row(expense: &Expense, name_of: &NameOf, usernames: &Usernames) -> Vec<RichBlockTableCell> {
    let short_id = kt_take(expense.id.value(), 8);
    let date = format_date(expense.created_at);
    let payer_name = plain_name(member(name_of, &expense.payer_id), usernames);
    let breakdown = sorted_by_display_name(expense.shares.iter(), |it| &it.member_id, name_of)
        .into_iter()
        .map(|share| {
            format!(
                "{} {}",
                plain_name(member(name_of, &share.member_id), usernames),
                format_amount(share.share_amount, &expense.currency)
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    let summary = format!(
        "{}\n{} · paid by {payer_name}\n{short_id} · {date}",
        expense.description,
        format_amount(expense.amount, &expense.currency)
    );
    vec![
        RichBlockTableCell::new(summary),
        RichBlockTableCell::new(format!("{}:\n{breakdown}", split_type_label(expense.split_type))),
    ]
}

pub fn build_settlement_list_message(
    settlements: &[Settlement],
    members: &[Member],
    usernames: &Usernames,
) -> InputRichMessage {
    if settlements.is_empty() {
        return InputRichMessage::paragraph("No settlements recorded yet — use /settle to log one.");
    }
    let name_of = name_of(members);
    let mut cells = vec![
        ["Date", "From", "To", "Amount"]
            .into_iter()
            .map(RichBlockTableCell::header)
            .collect(),
    ];
    cells.extend(settlements.iter().map(|settlement| {
        vec![
            RichBlockTableCell::new(format_date(settlement.created_at)),
            RichBlockTableCell::new(plain_name(member(&name_of, &settlement.from_member_id), usernames)),
            RichBlockTableCell::new(plain_name(member(&name_of, &settlement.to_member_id), usernames)),
            RichBlockTableCell::new(format_amount(settlement.amount, &settlement.currency)),
        ]
    }));
    InputRichMessage::table(cells, Some("Last 10 settlements:"))
}

pub fn member_roster(members: &[Member], usernames: &Usernames) -> String {
    let mut sorted: Vec<&Member> = members.iter().collect();
    sorted.sort_by(|a, b| kt_cmp(&a.display_name, &b.display_name));
    sorted
        .into_iter()
        .map(|it| mention_name(it, usernames))
        .collect::<Vec<_>>()
        .join(", ")
}

fn sorted_by_currency(payments_by_currency: &IndexMap<String, Vec<DebtPayment>>) -> Vec<(&String, &Vec<DebtPayment>)> {
    let mut sorted: Vec<_> = payments_by_currency.iter().collect();
    sorted.sort_by(|a, b| kt_cmp(a.0, b.0));
    sorted
}

pub fn format_balances(
    payments_by_currency: &IndexMap<String, Vec<DebtPayment>>,
    members: &[Member],
    viewer_id: &MemberId,
    usernames: &Usernames,
) -> String {
    let name_of = name_of(members);
    let lines: Vec<String> = sorted_by_currency(payments_by_currency)
        .into_iter()
        .flat_map(|(currency, payments)| {
            payments
                .iter()
                .filter(|it| it.from == *viewer_id || it.to == *viewer_id)
                .map(|payment| {
                    let amount = format_amount(payment.amount, currency);
                    if payment.from == *viewer_id {
                        format!(
                            "You owe {} {amount}",
                            mention_name(member(&name_of, &payment.to), usernames)
                        )
                    } else {
                        format!(
                            "{} owes you {amount}",
                            mention_name(member(&name_of, &payment.from), usernames)
                        )
                    }
                })
        })
        .collect();
    if lines.is_empty() {
        return "You're all settled up!".to_string();
    }
    format!("Balances:\n\n{}", lines.join("\n"))
}

fn every_payment(
    payments_by_currency: &IndexMap<String, Vec<DebtPayment>>,
    members: &[Member],
    usernames: &Usernames,
    verb: &str,
) -> Vec<String> {
    let name_of = name_of(members);
    sorted_by_currency(payments_by_currency)
        .into_iter()
        .flat_map(|(currency, payments)| {
            payments.iter().map(|payment| {
                let from = mention_name(member(&name_of, &payment.from), usernames);
                let to = mention_name(member(&name_of, &payment.to), usernames);
                format!("{from} {verb} {to} {}", format_amount(payment.amount, currency))
            })
        })
        .collect()
}

// Every member's debts, not only the viewer's, so each line names both people.
pub fn format_all_balances(
    payments_by_currency: &IndexMap<String, Vec<DebtPayment>>,
    members: &[Member],
    usernames: &Usernames,
) -> String {
    let lines = every_payment(payments_by_currency, members, usernames, "owes");
    if lines.is_empty() {
        return "Everyone's settled up!".to_string();
    }
    format!("Balances:\n\n{}", lines.join("\n"))
}

pub fn format_settle_suggestions(
    payments_by_currency: &IndexMap<String, Vec<DebtPayment>>,
    members: &[Member],
    usernames: &Usernames,
) -> String {
    let lines = every_payment(payments_by_currency, members, usernames, "to pay");
    if lines.is_empty() {
        return "Everyone's settled up — nothing to do!".to_string();
    }
    format!("Suggested settlements:\n\n{}", lines.join("\n"))
}

pub fn build_history_message(
    events: &[BalanceHistoryEvent],
    members: &[Member],
    usernames: &Usernames,
) -> InputRichMessage {
    if events.is_empty() {
        return InputRichMessage::paragraph("No history yet — use /split or /settle to get started.");
    }
    let name_of = name_of(members);
    let mut cells = vec![vec![
        RichBlockTableCell::header("Event"),
        RichBlockTableCell::header("Balances"),
    ]];
    cells.extend(events.iter().map(|it| history_row(it, &name_of, usernames)));
    InputRichMessage::table(cells, Some("Last 20 events:"))
}

fn history_row(event: &BalanceHistoryEvent, name_of: &NameOf, usernames: &Usernames) -> Vec<RichBlockTableCell> {
    let currency = event.currency();
    let event_cell = match event {
        BalanceHistoryEvent::Expense { expense, .. } => {
            let payer = plain_name(member(name_of, &expense.payer_id), usernames);
            format!(
                "{} · {} — {payer} paid {}",
                format_date(expense.created_at),
                expense.description,
                format_amount(expense.amount, currency)
            )
        }
        BalanceHistoryEvent::Settlement { settlement, .. } => {
            let from = plain_name(member(name_of, &settlement.from_member_id), usernames);
            let to = plain_name(member(name_of, &settlement.to_member_id), usernames);
            format!(
                "{} · {from} paid {to} {}",
                format_date(settlement.created_at),
                format_amount(settlement.amount, currency)
            )
        }
    };
    let payments = simplify_debts(event.balances_after());
    let owes_cell = if payments.is_empty() {
        format!("Everyone's settled up in {currency}")
    } else {
        payments
            .iter()
            .map(|payment| {
                let from = plain_name(member(name_of, &payment.from), usernames);
                let to = plain_name(member(name_of, &payment.to), usernames);
                format!("{from} owes {to} {}", format_amount(payment.amount, currency))
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    vec![RichBlockTableCell::new(event_cell), RichBlockTableCell::new(owes_cell)]
}
