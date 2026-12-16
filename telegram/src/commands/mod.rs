mod balances;
mod currency;
mod delete_expense;
mod dm_onboarding;
mod help;
mod lists;
mod settle;
mod split_expense;

pub use balances::{BalanceCommand, BalancesCommand, SettleSuggestCommand};
pub use currency::CurrencyCommand;
pub use delete_expense::DeleteExpenseCommand;
pub use dm_onboarding::{ADD_TO_GROUP_DEEP_LINK_PAYLOAD, DmFallbackCommand, DmStartCommand};
pub use help::*;
pub use lists::{ExpensesCommand, HistoryCommand, MembersCommand, SettlementsCommand, format_members};
pub use settle::SettleCommand;
pub use split_expense::SplitExpenseCommand;
pub(crate) use split_expense::cents;

use split_core::{GroupId, GroupRepository, Member, MemberRepository, PlatformDirectory};

use crate::formatting::Usernames;
use crate::identity::PLATFORM;
use crate::{BotError, BotResult};

pub(crate) fn require_group(
    group_repository: &dyn GroupRepository,
    group_id: &GroupId,
) -> BotResult<split_core::Group> {
    group_repository
        .find(group_id)?
        .ok_or_else(|| BotError::Invalid(format!("Group {group_id:?} not found")))
}

pub(crate) fn members_and_usernames(
    member_repository: &dyn MemberRepository,
    platform_directory: &dyn PlatformDirectory,
    group_id: &GroupId,
) -> BotResult<(Vec<Member>, Usernames)> {
    let members = member_repository.find_by_group(group_id)?;
    let ids: Vec<_> = members.iter().map(|it| it.id.clone()).collect();
    let usernames = platform_directory.find_usernames(PLATFORM, &ids)?;
    Ok((members, usernames))
}

pub(crate) fn unrecognized_mention(username: &str) -> String {
    format!("I don't recognize <code>@{username}</code> yet — ask them to run /start with me first.")
}
