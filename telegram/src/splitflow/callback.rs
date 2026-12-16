use std::rc::Rc;

use indexmap::IndexMap;
use split_core::{
    ExpenseRepository, ExpenseShare, Member, MemberId, MemberRepository, PlatformDirectory, SplitType,
    resolve_equal_split, resolve_exact_split,
};

use super::{
    PENDING_ENTER_PREFIX, PendingSplit, SPLIT_CANCEL_DATA, SPLIT_CONFIRM_DATA, SPLIT_MODE_EQUAL_DATA,
    SPLIT_MODE_EXACT_DATA, SPLIT_PICK_PREFIX, SplitFlowStage, SplitState, SplitStateStore, create_expense,
    send_participant_amount_prompt, split_actions_keyboard, split_actions_text, split_amounts_table,
    split_participant_keyboard,
};
use crate::BotResult;
use crate::api::TelegramApi;
use crate::commands::members_and_usernames;
use crate::formatting::{Usernames, format_expense_confirmation, member, mention_name, name_of};
use crate::router::CallbackContext;

const NO_LONGER_ACTIVE: &str = "This split is no longer active.";

pub struct SplitFlowCallbackHandler {
    split_state_store: Rc<SplitStateStore>,
    member_repository: Rc<dyn MemberRepository>,
    expense_repository: Rc<dyn ExpenseRepository>,
    platform_directory: Rc<dyn PlatformDirectory>,
    telegram_api: Rc<dyn TelegramApi>,
}

impl SplitFlowCallbackHandler {
    pub fn new(
        split_state_store: Rc<SplitStateStore>,
        member_repository: Rc<dyn MemberRepository>,
        expense_repository: Rc<dyn ExpenseRepository>,
        platform_directory: Rc<dyn PlatformDirectory>,
        telegram_api: Rc<dyn TelegramApi>,
    ) -> Self {
        Self {
            split_state_store,
            member_repository,
            expense_repository,
            platform_directory,
            telegram_api,
        }
    }

    pub fn handle(&self, context: &CallbackContext) -> BotResult<()> {
        if context.data.starts_with(PENDING_ENTER_PREFIX) {
            return self.enter_from_pending_list(context);
        }
        let Some(SplitState::Split(flow)) = self.split_state_store.find(context.chat_id, context.message_id)? else {
            return self.alert(context, NO_LONGER_ACTIVE);
        };
        let data = context.data.as_str();
        match flow.stage {
            SplitFlowStage::ChoosingMode if data == SPLIT_MODE_EQUAL_DATA => self.choose_equal(context, flow),
            SplitFlowStage::ChoosingMode if data == SPLIT_MODE_EXACT_DATA => self.choose_exact(context, flow),
            SplitFlowStage::EnteringAmounts if data.starts_with(SPLIT_PICK_PREFIX) => {
                self.pick_participant(context, flow)
            }
            SplitFlowStage::EnteringAmounts if data == SPLIT_CANCEL_DATA => self.cancel(context, flow),
            SplitFlowStage::EnteringAmounts if data == SPLIT_CONFIRM_DATA => self.confirm(context, flow),
            _ => self.alert(context, NO_LONGER_ACTIVE),
        }
    }

    fn alert(&self, context: &CallbackContext, text: &str) -> BotResult<()> {
        self.telegram_api
            .answer_callback_query(&context.callback_query_id, Some(text), true)?;
        Ok(())
    }

    fn answer(&self, context: &CallbackContext) -> BotResult<()> {
        self.telegram_api
            .answer_callback_query(&context.callback_query_id, None, false)?;
        Ok(())
    }

    // False once the tapper has been told off.
    fn require_invoker(&self, context: &CallbackContext, flow: &PendingSplit) -> BotResult<bool> {
        if context.member_id == flow.invoker_id {
            return Ok(true);
        }
        self.alert(context, "Only the person who started this split can do that.")?;
        Ok(false)
    }

    fn members_and_usernames(&self, flow: &PendingSplit) -> BotResult<(Vec<Member>, Usernames)> {
        members_and_usernames(
            self.member_repository.as_ref(),
            self.platform_directory.as_ref(),
            &flow.group_id,
        )
    }

    fn create_expense(
        &self,
        flow: &PendingSplit,
        split_type: SplitType,
        shares: Vec<ExpenseShare>,
    ) -> BotResult<split_core::Expense> {
        create_expense(
            self.expense_repository.as_ref(),
            &flow.group_id,
            &flow.description,
            flow.amount,
            &flow.currency,
            &flow.invoker_id,
            split_type,
            shares,
        )
    }

    fn choose_equal(&self, context: &CallbackContext, flow: PendingSplit) -> BotResult<()> {
        if !self.require_invoker(context, &flow)? {
            return Ok(());
        }
        let (members, usernames) = self.members_and_usernames(&flow)?;
        let shares = resolve_equal_split(flow.amount, &flow.invoker_id, &flow.participant_ids);
        let expense = self.create_expense(&flow, SplitType::Equal, shares)?;
        self.split_state_store
            .clear(context.chat_id, &SplitState::Split(flow.clone()))?;
        self.telegram_api.edit_message_text(
            context.chat_id,
            flow.prompt_message_id,
            &format_expense_confirmation(&expense, &members, &usernames),
            None,
        )?;
        self.answer(context)
    }

    fn choose_exact(&self, context: &CallbackContext, flow: PendingSplit) -> BotResult<()> {
        if !self.require_invoker(context, &flow)? {
            return Ok(());
        }
        let (members, usernames) = self.members_and_usernames(&flow)?;
        let name_of = name_of(&members);
        let no_amounts = IndexMap::new();
        self.telegram_api.edit_rich_message(
            context.chat_id,
            flow.prompt_message_id,
            &split_amounts_table(&flow.participant_ids, &no_amounts, &name_of, &usernames, &flow.currency),
            Some(&split_participant_keyboard(
                &flow.participant_ids,
                &no_amounts,
                &name_of,
                &usernames,
                &flow.currency,
            )),
        )?;
        let actions_message_id = self.telegram_api.send_message(
            context.chat_id,
            &split_actions_text(&no_amounts, flow.amount, &flow.currency),
            Some(&split_actions_keyboard(false)),
        )?;
        let first_participant_id = flow.participant_ids[0].clone();
        let prompt_message_id = send_participant_amount_prompt(
            context.chat_id,
            &first_participant_id,
            &members,
            &usernames,
            self.telegram_api.as_ref(),
        )?;
        let updated = PendingSplit {
            stage: SplitFlowStage::EnteringAmounts,
            actions_message_id: Some(actions_message_id),
            pending_participant_id: Some(first_participant_id),
            pending_prompt_message_id: Some(prompt_message_id),
            ..flow
        };
        self.split_state_store
            .set(context.chat_id, &SplitState::Split(updated))?;
        self.answer(context)
    }

    fn pick_participant(&self, context: &CallbackContext, flow: PendingSplit) -> BotResult<()> {
        let index = context.data[SPLIT_PICK_PREFIX.len()..].parse::<i32>().ok();
        let picked = index
            .and_then(|it| usize::try_from(it).ok())
            .and_then(|it| flow.participant_ids.get(it))
            .cloned();
        let Some(member_id) = picked else {
            return self.alert(context, NO_LONGER_ACTIVE);
        };
        if context.member_id != flow.invoker_id && context.member_id != member_id {
            return self.alert(
                context,
                "Only the person who started this split, or that participant, can do that.",
            );
        }
        self.assign_pending_participant(context, flow, member_id)
    }

    fn enter_from_pending_list(&self, context: &CallbackContext) -> BotResult<()> {
        let prompt_message_id = context.data[PENDING_ENTER_PREFIX.len()..].parse::<i64>().ok();
        let state = match prompt_message_id {
            Some(id) => self.split_state_store.find(context.chat_id, id)?,
            None => None,
        };
        let Some(SplitState::Split(flow)) = state else {
            return self.alert(context, NO_LONGER_ACTIVE);
        };
        if !flow.participant_ids.contains(&context.member_id) {
            return self.alert(context, "You're not part of this split.");
        }
        let member_id = context.member_id.clone();
        self.assign_pending_participant(context, flow, member_id)
    }

    fn assign_pending_participant(
        &self,
        context: &CallbackContext,
        flow: PendingSplit,
        member_id: MemberId,
    ) -> BotResult<()> {
        let (members, usernames) = self.members_and_usernames(&flow)?;
        let displaced_participant_id = flow
            .pending_participant_id
            .as_ref()
            .filter(|it| **it != context.member_id && **it != member_id);
        if let Some(displaced) = displaced_participant_id {
            let displaced_name = mention_name(member(&name_of(&members), displaced), &usernames);
            self.telegram_api.send_message(
                context.chat_id,
                &format!(
                    "{displaced_name}, someone else is entering their amount now — tap \"Enter your amount\" again when you're ready."
                ),
                None,
            )?;
        } else if let Some(stale_prompt) = flow.pending_prompt_message_id {
            self.telegram_api.delete_message(context.chat_id, stale_prompt)?;
        }
        let prompt_message_id = send_participant_amount_prompt(
            context.chat_id,
            &member_id,
            &members,
            &usernames,
            self.telegram_api.as_ref(),
        )?;
        let updated = PendingSplit {
            pending_participant_id: Some(member_id),
            pending_prompt_message_id: Some(prompt_message_id),
            pending_is_auto_advance: false,
            ..flow
        };
        self.split_state_store
            .set(context.chat_id, &SplitState::Split(updated))?;
        self.answer(context)
    }

    fn cancel(&self, context: &CallbackContext, flow: PendingSplit) -> BotResult<()> {
        if !self.require_invoker(context, &flow)? {
            return Ok(());
        }
        if let Some(prompt) = flow.pending_prompt_message_id {
            self.telegram_api.delete_message(context.chat_id, prompt)?;
        }
        self.telegram_api
            .edit_message_text(context.chat_id, flow.prompt_message_id, "Split cancelled.", None)?;
        if let Some(actions) = flow.actions_message_id {
            self.telegram_api
                .edit_message_text(context.chat_id, actions, "Split cancelled.", None)?;
        }
        self.split_state_store
            .clear(context.chat_id, &SplitState::Split(flow))?;
        self.answer(context)
    }

    fn confirm(&self, context: &CallbackContext, flow: PendingSplit) -> BotResult<()> {
        if !self.require_invoker(context, &flow)? {
            return Ok(());
        }
        let shares = match resolve_exact_split(flow.amount, &flow.amounts_entered) {
            Ok(shares) => shares,
            Err(mismatch) => return self.alert(context, &mismatch.to_string()),
        };
        let (members, usernames) = self.members_and_usernames(&flow)?;
        let expense = self.create_expense(&flow, SplitType::Exact, shares)?;
        self.split_state_store
            .clear(context.chat_id, &SplitState::Split(flow.clone()))?;
        let confirmation = format_expense_confirmation(&expense, &members, &usernames);
        self.telegram_api
            .edit_message_text(context.chat_id, flow.prompt_message_id, &confirmation, None)?;
        if let Some(actions) = flow.actions_message_id {
            self.telegram_api
                .edit_message_text(context.chat_id, actions, &confirmation, None)?;
        }
        self.answer(context)
    }
}
