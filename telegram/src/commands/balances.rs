use std::rc::Rc;

use indexmap::IndexMap;
use split_core::{
    DebtPayment, ExpenseRepository, GroupId, GroupRepository, Member, MemberRepository, PlatformDirectory,
    SettlementRepository, compute_balances, distinct_currencies, simplify_debts,
};

use super::{members_and_usernames, require_group};
use crate::BotResult;
use crate::api::TelegramApi;
use crate::formatting::{Usernames, format_all_balances, format_balances, format_settle_suggestions};
use crate::router::CommandContext;

// The repositories every balance view reads: who owes whom, per currency, after simplifying debts.
struct Ledger {
    group_repository: Rc<dyn GroupRepository>,
    member_repository: Rc<dyn MemberRepository>,
    expense_repository: Rc<dyn ExpenseRepository>,
    settlement_repository: Rc<dyn SettlementRepository>,
    platform_directory: Rc<dyn PlatformDirectory>,
}

type Payments = IndexMap<String, Vec<DebtPayment>>;

impl Ledger {
    fn payments(&self, group_id: &GroupId) -> BotResult<(Payments, Vec<Member>, Usernames)> {
        require_group(self.group_repository.as_ref(), group_id)?;
        let expenses = self.expense_repository.list_active(group_id)?;
        let settlements = self.settlement_repository.list_active(group_id)?;
        let payments = distinct_currencies(&expenses, &settlements)
            .into_iter()
            .map(|currency| {
                let payments = simplify_debts(&compute_balances(&currency, &expenses, &settlements));
                (currency, payments)
            })
            .collect();
        let (members, usernames) = members_and_usernames(
            self.member_repository.as_ref(),
            self.platform_directory.as_ref(),
            group_id,
        )?;
        Ok((payments, members, usernames))
    }
}

macro_rules! ledger_command {
    ($name:ident, |$context:ident, $payments:ident, $members:ident, $usernames:ident| $text:expr) => {
        pub struct $name {
            ledger: Ledger,
            telegram_api: Rc<dyn TelegramApi>,
        }

        impl $name {
            pub fn new(
                group_repository: Rc<dyn GroupRepository>,
                member_repository: Rc<dyn MemberRepository>,
                expense_repository: Rc<dyn ExpenseRepository>,
                settlement_repository: Rc<dyn SettlementRepository>,
                platform_directory: Rc<dyn PlatformDirectory>,
                telegram_api: Rc<dyn TelegramApi>,
            ) -> Self {
                let ledger = Ledger {
                    group_repository,
                    member_repository,
                    expense_repository,
                    settlement_repository,
                    platform_directory,
                };
                Self { ledger, telegram_api }
            }

            pub fn handle(&self, $context: &CommandContext) -> BotResult<()> {
                let ($payments, $members, $usernames) = self.ledger.payments(&$context.group_id)?;
                self.telegram_api.send_message($context.chat_id, &$text, None)?;
                Ok(())
            }
        }
    };
}

ledger_command!(BalanceCommand, |context, payments, members, usernames| format_balances(
    &payments,
    &members,
    &context.member_id,
    &usernames
));
ledger_command!(BalancesCommand, |context, payments, members, usernames| {
    format_all_balances(&payments, &members, &usernames)
});
ledger_command!(SettleSuggestCommand, |context, payments, members, usernames| {
    format_settle_suggestions(&payments, &members, &usernames)
});
