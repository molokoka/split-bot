use split_core::{GroupId, MemberId};
use split_telegram::router::CommandContext;

mod balance;
mod balances;
mod commands_command;
mod currency;
mod delete_expense;
mod dm_onboarding;
mod expenses;
mod help;
mod history;
mod members;
mod settle;
mod settle_suggest;
mod settlements;
mod split_expense;

pub fn context(member_id: &MemberId, external_user_id: &str, group_id: &GroupId, args: &str) -> CommandContext {
    CommandContext {
        chat_id: -100,
        member_id: member_id.clone(),
        external_user_id: external_user_id.to_string(),
        group_id: group_id.clone(),
        args: args.to_string(),
    }
}

pub fn sent(text: &str) -> (i64, String) {
    (-100, text.to_string())
}
