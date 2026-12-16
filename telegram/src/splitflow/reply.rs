use std::rc::Rc;

use split_core::{MemberRepository, PlatformDirectory};

use super::{
    PendingSplit, SplitFlowStage, SplitState, SplitStateStore, send_participant_amount_prompt, split_actions_keyboard,
    split_actions_text, split_amounts_table, split_is_ready_to_confirm, split_participant_keyboard,
};
use crate::BotResult;
use crate::api::TelegramApi;
use crate::commands::{cents, members_and_usernames};
use crate::decimal::{Decimal, DecimalError};
use crate::formatting::name_of;
use crate::router::ReplyContext;
use crate::text::kt_trim;

pub struct SplitFlowReplyHandler {
    split_state_store: Rc<SplitStateStore>,
    member_repository: Rc<dyn MemberRepository>,
    platform_directory: Rc<dyn PlatformDirectory>,
    telegram_api: Rc<dyn TelegramApi>,
}

impl SplitFlowReplyHandler {
    pub fn new(
        split_state_store: Rc<SplitStateStore>,
        member_repository: Rc<dyn MemberRepository>,
        platform_directory: Rc<dyn PlatformDirectory>,
        telegram_api: Rc<dyn TelegramApi>,
    ) -> Self {
        Self {
            split_state_store,
            member_repository,
            platform_directory,
            telegram_api,
        }
    }

    pub fn handle(&self, context: &ReplyContext) -> BotResult<()> {
        let Some(SplitState::Split(flow)) = self
            .split_state_store
            .find(context.chat_id, context.reply_to_message_id)?
        else {
            return Ok(());
        };
        if flow.stage != SplitFlowStage::EnteringAmounts
            || Some(context.reply_to_message_id) != flow.pending_prompt_message_id
        {
            return Ok(());
        }
        let Some(pending_participant_id) = flow.pending_participant_id.clone() else {
            return Ok(());
        };
        if context.member_id != flow.invoker_id && context.member_id != pending_participant_id {
            return Ok(());
        }

        let amount = Decimal::parse_ascii(kt_trim(&context.text)).filter(|it| it.scale() <= 2 && it.signum() > 0);
        let Some(amount) = amount else {
            self.telegram_api.send_message(
                context.chat_id,
                "That doesn't look like an amount — reply with a positive number with at most 2 decimal places, e.g. 42.50.",
                None,
            )?;
            return Ok(());
        };
        if amount.is_above_cap() {
            self.telegram_api
                .send_message(context.chat_id, &DecimalError::AboveCap.to_string(), None)?;
            return Ok(());
        }
        let amount = cents(&amount)?;

        let mut updated_amounts = flow.amounts_entered.clone();
        updated_amounts.insert(pending_participant_id, amount);
        let (members, usernames) = members_and_usernames(
            self.member_repository.as_ref(),
            self.platform_directory.as_ref(),
            &flow.group_id,
        )?;
        let name_of = name_of(&members);

        self.telegram_api.edit_rich_message(
            context.chat_id,
            flow.prompt_message_id,
            &split_amounts_table(
                &flow.participant_ids,
                &updated_amounts,
                &name_of,
                &usernames,
                &flow.currency,
            ),
            Some(&split_participant_keyboard(
                &flow.participant_ids,
                &updated_amounts,
                &name_of,
                &usernames,
                &flow.currency,
            )),
        )?;
        let can_confirm = split_is_ready_to_confirm(&flow.participant_ids, &updated_amounts, flow.amount);
        let new_actions_message_id = match flow.actions_message_id {
            Some(old_actions_message_id) => {
                self.telegram_api
                    .delete_message(context.chat_id, old_actions_message_id)?;
                Some(self.telegram_api.send_message(
                    context.chat_id,
                    &split_actions_text(&updated_amounts, flow.amount, &flow.currency),
                    Some(&split_actions_keyboard(can_confirm)),
                )?)
            }
            None => None,
        };

        let next_participant_id = if flow.pending_is_auto_advance {
            flow.participant_ids
                .iter()
                .find(|it| !updated_amounts.contains_key(*it))
                .cloned()
        } else {
            None
        };
        let (pending_participant_id, pending_prompt_message_id) = match next_participant_id {
            Some(next) => {
                let prompt = send_participant_amount_prompt(
                    context.chat_id,
                    &next,
                    &members,
                    &usernames,
                    self.telegram_api.as_ref(),
                )?;
                (Some(next), Some(prompt))
            }
            None => (None, None),
        };
        let updated = PendingSplit {
            amounts_entered: updated_amounts,
            actions_message_id: new_actions_message_id.or(flow.actions_message_id),
            pending_participant_id,
            pending_prompt_message_id,
            pending_is_auto_advance: true,
            ..flow
        };
        self.split_state_store.set(context.chat_id, &SplitState::Split(updated))
    }
}
