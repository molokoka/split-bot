use std::rc::Rc;

use split_core::{
    ExpenseRepository, GroupRepository, Member, MemberRepository, PlatformDirectory, SettlementRepository,
    compute_balance_history_all,
};

use super::{members_and_usernames, require_group};
use crate::BotResult;
use crate::api::TelegramApi;
use crate::formatting::{
    Usernames, build_expense_list_message, build_history_message, build_settlement_list_message, escape_html,
    mention_name,
};
use crate::router::CommandContext;
use crate::splitflow::{SplitStateStore, build_pending_splits_message, pending_splits_keyboard};
use crate::text::kt_trim;

fn last<T>(mut items: Vec<T>, n: usize) -> Vec<T> {
    let start = items.len().saturating_sub(n);
    items.drain(..start);
    items
}

pub struct ExpensesCommand {
    group_repository: Rc<dyn GroupRepository>,
    member_repository: Rc<dyn MemberRepository>,
    expense_repository: Rc<dyn ExpenseRepository>,
    platform_directory: Rc<dyn PlatformDirectory>,
    telegram_api: Rc<dyn TelegramApi>,
    split_state_store: Rc<SplitStateStore>,
}

impl ExpensesCommand {
    pub fn new(
        group_repository: Rc<dyn GroupRepository>,
        member_repository: Rc<dyn MemberRepository>,
        expense_repository: Rc<dyn ExpenseRepository>,
        platform_directory: Rc<dyn PlatformDirectory>,
        telegram_api: Rc<dyn TelegramApi>,
        split_state_store: Rc<SplitStateStore>,
    ) -> Self {
        Self {
            group_repository,
            member_repository,
            expense_repository,
            platform_directory,
            telegram_api,
            split_state_store,
        }
    }

    pub fn handle(&self, context: &CommandContext) -> BotResult<()> {
        require_group(self.group_repository.as_ref(), &context.group_id)?;
        if kt_trim(&context.args) == "pending" {
            return self.handle_pending(context);
        }
        let mut expenses = self.expense_repository.list_active(&context.group_id)?;
        expenses.sort_by_key(|it| it.created_at);
        let expenses = last(expenses, 10);
        let (members, usernames) = self.members_and_usernames(context)?;
        self.telegram_api.send_rich_message(
            context.chat_id,
            &build_expense_list_message(&expenses, &members, &usernames),
            None,
        )?;
        Ok(())
    }

    fn handle_pending(&self, context: &CommandContext) -> BotResult<()> {
        let flows = self.split_state_store.list_open_splits(&context.group_id)?;
        let (members, usernames) = self.members_and_usernames(context)?;
        let keyboard = (!flows.is_empty()).then(|| pending_splits_keyboard(&flows));
        self.telegram_api.send_rich_message(
            context.chat_id,
            &build_pending_splits_message(&flows, &members, &usernames),
            keyboard.as_ref(),
        )?;
        Ok(())
    }

    fn members_and_usernames(&self, context: &CommandContext) -> BotResult<(Vec<Member>, Usernames)> {
        members_and_usernames(
            self.member_repository.as_ref(),
            self.platform_directory.as_ref(),
            &context.group_id,
        )
    }
}

pub struct SettlementsCommand {
    group_repository: Rc<dyn GroupRepository>,
    member_repository: Rc<dyn MemberRepository>,
    settlement_repository: Rc<dyn SettlementRepository>,
    platform_directory: Rc<dyn PlatformDirectory>,
    telegram_api: Rc<dyn TelegramApi>,
}

impl SettlementsCommand {
    pub fn new(
        group_repository: Rc<dyn GroupRepository>,
        member_repository: Rc<dyn MemberRepository>,
        settlement_repository: Rc<dyn SettlementRepository>,
        platform_directory: Rc<dyn PlatformDirectory>,
        telegram_api: Rc<dyn TelegramApi>,
    ) -> Self {
        Self {
            group_repository,
            member_repository,
            settlement_repository,
            platform_directory,
            telegram_api,
        }
    }

    pub fn handle(&self, context: &CommandContext) -> BotResult<()> {
        require_group(self.group_repository.as_ref(), &context.group_id)?;
        let mut settlements = self.settlement_repository.list_active(&context.group_id)?;
        settlements.sort_by_key(|it| it.created_at);
        let settlements = last(settlements, 10);
        let (members, usernames) = members_and_usernames(
            self.member_repository.as_ref(),
            self.platform_directory.as_ref(),
            &context.group_id,
        )?;
        self.telegram_api.send_rich_message(
            context.chat_id,
            &build_settlement_list_message(&settlements, &members, &usernames),
            None,
        )?;
        Ok(())
    }
}

pub struct HistoryCommand {
    group_repository: Rc<dyn GroupRepository>,
    member_repository: Rc<dyn MemberRepository>,
    expense_repository: Rc<dyn ExpenseRepository>,
    settlement_repository: Rc<dyn SettlementRepository>,
    platform_directory: Rc<dyn PlatformDirectory>,
    telegram_api: Rc<dyn TelegramApi>,
}

impl HistoryCommand {
    pub fn new(
        group_repository: Rc<dyn GroupRepository>,
        member_repository: Rc<dyn MemberRepository>,
        expense_repository: Rc<dyn ExpenseRepository>,
        settlement_repository: Rc<dyn SettlementRepository>,
        platform_directory: Rc<dyn PlatformDirectory>,
        telegram_api: Rc<dyn TelegramApi>,
    ) -> Self {
        Self {
            group_repository,
            member_repository,
            expense_repository,
            settlement_repository,
            platform_directory,
            telegram_api,
        }
    }

    pub fn handle(&self, context: &CommandContext) -> BotResult<()> {
        require_group(self.group_repository.as_ref(), &context.group_id)?;
        let expenses = self.expense_repository.list_active(&context.group_id)?;
        let settlements = self.settlement_repository.list_active(&context.group_id)?;
        let events = last(compute_balance_history_all(&expenses, &settlements), 20);
        let (members, usernames) = members_and_usernames(
            self.member_repository.as_ref(),
            self.platform_directory.as_ref(),
            &context.group_id,
        )?;
        self.telegram_api.send_rich_message(
            context.chat_id,
            &build_history_message(&events, &members, &usernames),
            None,
        )?;
        Ok(())
    }
}

pub struct MembersCommand {
    member_repository: Rc<dyn MemberRepository>,
    platform_directory: Rc<dyn PlatformDirectory>,
    telegram_api: Rc<dyn TelegramApi>,
}

impl MembersCommand {
    pub fn new(
        member_repository: Rc<dyn MemberRepository>,
        platform_directory: Rc<dyn PlatformDirectory>,
        telegram_api: Rc<dyn TelegramApi>,
    ) -> Self {
        Self {
            member_repository,
            platform_directory,
            telegram_api,
        }
    }

    pub fn handle(&self, context: &CommandContext) -> BotResult<()> {
        let (members, usernames) = members_and_usernames(
            self.member_repository.as_ref(),
            self.platform_directory.as_ref(),
            &context.group_id,
        )?;
        self.telegram_api
            .send_message(context.chat_id, &format_members(&members, &usernames), None)?;
        Ok(())
    }
}

pub fn format_members(members: &[Member], usernames: &Usernames) -> String {
    if members.is_empty() {
        return "No members yet.".to_string();
    }
    let lines: Vec<String> = members
        .iter()
        .map(|member| {
            let nametag = mention_name(member, usernames);
            if usernames.contains_key(&member.id) {
                format!("• {nametag} ({})", escape_html(&member.display_name))
            } else {
                format!("• {nametag}")
            }
        })
        .collect();
    format!("Members:\n\n{}", lines.join("\n"))
}
