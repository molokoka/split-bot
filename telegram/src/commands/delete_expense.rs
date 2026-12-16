use std::rc::Rc;

use split_core::{ExpenseRepository, GroupRepository, can_delete_expense, now_utc};

use super::require_group;
use crate::BotResult;
use crate::api::TelegramApi;
use crate::formatting::{escape_html, format_amount};
use crate::router::CommandContext;
use crate::text::kt_trim;

pub struct DeleteExpenseCommand {
    group_repository: Rc<dyn GroupRepository>,
    expense_repository: Rc<dyn ExpenseRepository>,
    telegram_api: Rc<dyn TelegramApi>,
}

// Kotlin's startsWith(prefix, ignoreCase = true); expense ids are ASCII UUIDs.
fn starts_with_ignoring_case(text: &str, prefix: &str) -> bool {
    prefix.is_ascii()
        && text.len() >= prefix.len()
        && text.as_bytes()[..prefix.len()].eq_ignore_ascii_case(prefix.as_bytes())
}

impl DeleteExpenseCommand {
    pub fn new(
        group_repository: Rc<dyn GroupRepository>,
        expense_repository: Rc<dyn ExpenseRepository>,
        telegram_api: Rc<dyn TelegramApi>,
    ) -> Self {
        Self {
            group_repository,
            expense_repository,
            telegram_api,
        }
    }

    pub fn handle(&self, context: &CommandContext) -> BotResult<()> {
        let id_prefix = kt_trim(&context.args);
        if id_prefix.is_empty() {
            self.telegram_api.send_message(
                context.chat_id,
                "Usage: /delete <code>id</code> (see /expenses for ids)",
                None,
            )?;
            return Ok(());
        }
        require_group(self.group_repository.as_ref(), &context.group_id)?;
        let expense = self
            .expense_repository
            .list_active(&context.group_id)?
            .into_iter()
            .find(|it| starts_with_ignoring_case(it.id.value(), id_prefix));
        let Some(expense) = expense else {
            self.telegram_api.send_message(
                context.chat_id,
                &format!(
                    "No active expense found matching \"{}\" — check /expenses.",
                    escape_html(id_prefix)
                ),
                None,
            )?;
            return Ok(());
        };

        let admins = self.telegram_api.get_chat_administrators(context.chat_id)?;
        let is_admin = admins
            .iter()
            .any(|it| it.user.id.to_string() == context.external_user_id);
        if !can_delete_expense(&expense, &context.member_id, is_admin) {
            self.telegram_api.send_message(
                context.chat_id,
                "Only the payer or a group admin can delete this expense.",
                None,
            )?;
            return Ok(());
        }

        self.expense_repository.soft_delete(&expense.id, now_utc())?;
        self.telegram_api.send_message(
            context.chat_id,
            &format!(
                "Expense deleted:\n\n\"{}\" ({}).",
                escape_html(&expense.description),
                format_amount(expense.amount, &expense.currency)
            ),
            None,
        )?;
        Ok(())
    }
}
