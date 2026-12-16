use std::rc::Rc;

use split_core::{GroupRepository, PlatformDirectory, SettlementId, SettlementRepository, create_settlement, now_utc};

use super::{require_group, unrecognized_mention};
use crate::api::TelegramApi;
use crate::decimal::DecimalError;
use crate::formatting::format_amount;
use crate::identity::{PLATFORM, new_id};
use crate::parsing::parse_settle_args;
use crate::router::CommandContext;
use crate::{BotError, BotResult};

pub struct SettleCommand {
    platform_directory: Rc<dyn PlatformDirectory>,
    group_repository: Rc<dyn GroupRepository>,
    settlement_repository: Rc<dyn SettlementRepository>,
    telegram_api: Rc<dyn TelegramApi>,
}

impl SettleCommand {
    pub fn new(
        platform_directory: Rc<dyn PlatformDirectory>,
        group_repository: Rc<dyn GroupRepository>,
        settlement_repository: Rc<dyn SettlementRepository>,
        telegram_api: Rc<dyn TelegramApi>,
    ) -> Self {
        Self {
            platform_directory,
            group_repository,
            settlement_repository,
            telegram_api,
        }
    }

    pub fn handle(&self, context: &CommandContext) -> BotResult<()> {
        let parsed = match parse_settle_args(&context.args) {
            Ok(parsed) => parsed,
            Err(message) => return self.reply(context, message.as_deref().unwrap_or("Invalid /settle usage")),
        };
        let Some(counterparty_id) = self
            .platform_directory
            .find_member_by_username(PLATFORM, &parsed.counterparty_username)?
        else {
            return self.reply(context, &unrecognized_mention(&parsed.counterparty_username));
        };
        let group = require_group(self.group_repository.as_ref(), &context.group_id)?;

        // Checked on the amount as typed, so the message quotes it the way Kotlin's BigDecimal printed it.
        if parsed.amount.signum() <= 0 {
            return self.reply(
                context,
                &format!(
                    "Settlement amount must be positive, was {}",
                    parsed.amount.to_java_string()
                ),
            );
        }
        if context.member_id == counterparty_id {
            return self.reply(context, "Cannot settle with yourself");
        }
        let amount = match parsed.amount.to_cents() {
            Ok(amount) => amount,
            Err(DecimalError::AboveCap) => return self.reply(context, &DecimalError::AboveCap.to_string()),
            Err(error) => return Err(BotError::Invalid(error.to_string())),
        };
        let settlement = create_settlement(
            SettlementId::new(new_id()),
            context.group_id.clone(),
            group.default_currency,
            context.member_id.clone(),
            counterparty_id,
            amount,
            context.member_id.clone(),
            now_utc(),
        )
        .map_err(|it| BotError::Invalid(it.to_string()))?;

        self.settlement_repository.create(&settlement)?;
        self.reply(
            context,
            &format!(
                "Settlement recorded:\n\nYou paid {}.",
                format_amount(settlement.amount, &settlement.currency)
            ),
        )
    }

    fn reply(&self, context: &CommandContext, text: &str) -> BotResult<()> {
        self.telegram_api.send_message(context.chat_id, text, None)?;
        Ok(())
    }
}
