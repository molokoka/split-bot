use indexmap::IndexMap;
use split_core::{Cents, Member, MemberId, format_cents};

use super::{PendingSplit, SplitDraftField};
use crate::api::{InlineKeyboardButton, InlineKeyboardMarkup, InputRichMessage, RichBlockTableCell};
use crate::formatting::{NameOf, Usernames, format_amount, member, name_of, plain_name};

pub const SPLIT_MODE_PROMPT: &str = "How should this be split?";
pub const SPLIT_MODE_EQUAL_DATA: &str = "split:mode:equal";
pub const SPLIT_MODE_EXACT_DATA: &str = "split:mode:exact";
pub const SPLIT_CANCEL_DATA: &str = "split:cancel";
pub const SPLIT_CONFIRM_DATA: &str = "split:confirm";
pub const SPLIT_PICK_PREFIX: &str = "split:pick:";
pub const PENDING_ENTER_PREFIX: &str = "pending:enter:";

pub fn split_pick_data(index: usize) -> String {
    format!("{SPLIT_PICK_PREFIX}{index}")
}

pub fn split_mode_keyboard() -> InlineKeyboardMarkup {
    InlineKeyboardMarkup {
        inline_keyboard: vec![vec![
            InlineKeyboardButton::callback("Equal", SPLIT_MODE_EQUAL_DATA),
            InlineKeyboardButton::callback("Exact", SPLIT_MODE_EXACT_DATA),
        ]],
    }
}

pub fn split_amounts_table(
    participant_ids: &[MemberId],
    amounts_entered: &IndexMap<MemberId, Cents>,
    name_of: &NameOf,
    usernames: &Usernames,
    currency: &str,
) -> InputRichMessage {
    let mut cells = vec![vec![
        RichBlockTableCell::header("Person"),
        RichBlockTableCell::header("Amount"),
    ]];
    cells.extend(participant_ids.iter().map(|member_id| {
        let amount_text = amounts_entered
            .get(member_id)
            .map_or("—".to_string(), |it| format_amount(*it, currency));
        vec![
            RichBlockTableCell::new(plain_name(member(name_of, member_id), usernames)),
            RichBlockTableCell::new(amount_text),
        ]
    }));
    InputRichMessage::table(cells, None)
}

pub fn split_participant_keyboard(
    participant_ids: &[MemberId],
    amounts_entered: &IndexMap<MemberId, Cents>,
    name_of: &NameOf,
    usernames: &Usernames,
    currency: &str,
) -> InlineKeyboardMarkup {
    let rows = participant_ids
        .iter()
        .enumerate()
        .map(|(index, member_id)| {
            let name = plain_name(member(name_of, member_id), usernames);
            let label = match amounts_entered.get(member_id) {
                Some(entered) => format!("{name} ✓ {}", format_amount(*entered, currency)),
                None => name,
            };
            vec![InlineKeyboardButton::callback(label, split_pick_data(index))]
        })
        .collect();
    InlineKeyboardMarkup { inline_keyboard: rows }
}

pub fn split_amount_prompt_text(name: &str) -> String {
    format!("How much is {name}'s share? Reply to this message with an amount.")
}

pub fn split_draft_prompt_text(awaiting: SplitDraftField, currency: &str, known_usernames: &[String]) -> String {
    match awaiting {
        SplitDraftField::Description => {
            "What's this expense for? Reply with a short description, e.g. \"dinner\".".to_string()
        }
        SplitDraftField::Amount => format!(
            "How much, and in what currency? Reply with an amount, e.g. 90 or 90 EUR (defaults to {currency})."
        ),
        SplitDraftField::Participants if known_usernames.is_empty() => {
            "Who split this with you? Reply with their usernames, e.g. <code>@alice @bob</code> — they'll need to send me /start first so I recognize them.".to_string()
        }
        SplitDraftField::Participants => format!(
            "Who split this with you? Reply with their usernames. Members:\n\n{}",
            known_usernames.iter().map(|it| format!("• @{it}")).collect::<Vec<_>>().join("\n")
        ),
    }
}

pub fn split_actions_text(amounts_entered: &IndexMap<MemberId, Cents>, amount: Cents, currency: &str) -> String {
    format!(
        "Entered {} {currency} of {}",
        format_cents(amounts_entered.values().sum()),
        format_amount(amount, currency)
    )
}

pub fn split_actions_keyboard(can_confirm: bool) -> InlineKeyboardMarkup {
    let mut row = vec![InlineKeyboardButton::callback("Cancel", SPLIT_CANCEL_DATA)];
    if can_confirm {
        row.push(InlineKeyboardButton::callback("Confirm", SPLIT_CONFIRM_DATA));
    }
    InlineKeyboardMarkup {
        inline_keyboard: vec![row],
    }
}

pub fn split_is_ready_to_confirm(
    participant_ids: &[MemberId],
    amounts_entered: &IndexMap<MemberId, Cents>,
    amount: Cents,
) -> bool {
    participant_ids.iter().all(|it| amounts_entered.contains_key(it))
        && amounts_entered.values().sum::<Cents>() == amount
}

pub fn pending_split_enter_data(prompt_message_id: i64) -> String {
    format!("{PENDING_ENTER_PREFIX}{prompt_message_id}")
}

pub fn build_pending_splits_message(
    flows: &[PendingSplit],
    members: &[Member],
    usernames: &Usernames,
) -> InputRichMessage {
    if flows.is_empty() {
        return InputRichMessage::paragraph("No pending splits.");
    }
    let name_of = name_of(members);
    let mut cells = vec![vec![
        RichBlockTableCell::header("Split"),
        RichBlockTableCell::header("Status"),
    ]];
    cells.extend(flows.iter().map(|flow| {
        let summary = format!("{}\n{}", flow.description, format_amount(flow.amount, &flow.currency));
        let status = flow
            .participant_ids
            .iter()
            .map(|member_id| {
                let name = plain_name(member(&name_of, member_id), usernames);
                let amount = flow
                    .amounts_entered
                    .get(member_id)
                    .map_or("—".to_string(), |it| format_amount(*it, &flow.currency));
                format!("{name} {amount}")
            })
            .collect::<Vec<_>>()
            .join("\n");
        vec![RichBlockTableCell::new(summary), RichBlockTableCell::new(status)]
    }));
    InputRichMessage::table(cells, None)
}

pub fn pending_splits_keyboard(flows: &[PendingSplit]) -> InlineKeyboardMarkup {
    InlineKeyboardMarkup {
        inline_keyboard: flows
            .iter()
            .map(|flow| {
                vec![InlineKeyboardButton::callback(
                    format!("Enter your amount — {}", flow.description),
                    pending_split_enter_data(flow.prompt_message_id),
                )]
            })
            .collect(),
    }
}
