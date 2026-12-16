use std::rc::Rc;

use indexmap::IndexMap;
use split_core::{
    Cents, Expense, ExpenseId, ExpenseRepository, ExpenseShare, GroupId, Member, MemberId, MemberRepository,
    PlatformDirectory, SplitType, format_cents, now_utc, resolve_equal_split, resolve_exact_split,
};

use super::{
    PendingSplit, SPLIT_MODE_PROMPT, SplitFlowStage, SplitState, SplitStateStore, split_actions_keyboard,
    split_actions_text, split_amount_prompt_text, split_amounts_table, split_mode_keyboard, split_participant_keyboard,
};
use crate::api::TelegramApi;
use crate::commands::members_and_usernames;
use crate::formatting::{Usernames, format_amount, format_expense_confirmation, member, mention_name, name_of};
use crate::identity::{PLATFORM, new_id};
use crate::{BotError, BotResult};

pub fn known_usernames_excluding(
    member_repository: &dyn MemberRepository,
    platform_directory: &dyn PlatformDirectory,
    group_id: &GroupId,
    excluding: &MemberId,
) -> BotResult<Vec<String>> {
    let members: Vec<Member> = member_repository
        .find_by_group(group_id)?
        .into_iter()
        .filter(|it| it.id != *excluding)
        .collect();
    let ids: Vec<MemberId> = members.iter().map(|it| it.id.clone()).collect();
    let usernames = platform_directory.find_usernames(PLATFORM, &ids)?;
    Ok(members.iter().filter_map(|it| usernames.get(&it.id).cloned()).collect())
}

pub(crate) fn send_participant_amount_prompt(
    chat_id: i64,
    member_id: &MemberId,
    members: &[Member],
    usernames: &Usernames,
    telegram_api: &dyn TelegramApi,
) -> BotResult<i64> {
    let name = mention_name(member(&name_of(members), member_id), usernames);
    Ok(telegram_api.send_force_reply_prompt(chat_id, &split_amount_prompt_text(&name))?)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn create_expense(
    expense_repository: &dyn ExpenseRepository,
    group_id: &GroupId,
    description: &str,
    amount: Cents,
    currency: &str,
    invoker_id: &MemberId,
    split_type: SplitType,
    shares: Vec<ExpenseShare>,
) -> BotResult<Expense> {
    let expense = Expense {
        id: ExpenseId::new(new_id()),
        group_id: group_id.clone(),
        currency: currency.to_string(),
        description: description.to_string(),
        amount,
        payer_id: invoker_id.clone(),
        split_type,
        created_by: invoker_id.clone(),
        created_at: now_utc(),
        shares,
        deleted_at: None,
    };
    expense_repository.create(&expense)?;
    Ok(expense)
}

pub struct NewSplit {
    pub chat_id: i64,
    pub invoker_id: MemberId,
    pub group_id: GroupId,
    pub description: String,
    pub amount: Cents,
    pub currency: String,
    pub mentioned_member_ids: Vec<MemberId>,
    pub exact_amounts: Option<Vec<Cents>>,
    pub split_type_hint: Option<SplitType>,
}

pub struct SplitFlowStarter {
    split_state_store: Rc<SplitStateStore>,
    member_repository: Rc<dyn MemberRepository>,
    platform_directory: Rc<dyn PlatformDirectory>,
    expense_repository: Rc<dyn ExpenseRepository>,
    telegram_api: Rc<dyn TelegramApi>,
}

impl SplitFlowStarter {
    pub fn new(
        split_state_store: Rc<SplitStateStore>,
        member_repository: Rc<dyn MemberRepository>,
        platform_directory: Rc<dyn PlatformDirectory>,
        expense_repository: Rc<dyn ExpenseRepository>,
        telegram_api: Rc<dyn TelegramApi>,
    ) -> Self {
        Self {
            split_state_store,
            member_repository,
            platform_directory,
            expense_repository,
            telegram_api,
        }
    }

    pub fn start(&self, split: NewSplit) -> BotResult<()> {
        let mut participant_ids = vec![split.invoker_id.clone()];
        for id in &split.mentioned_member_ids {
            if !participant_ids.contains(id) {
                participant_ids.push(id.clone());
            }
        }
        if let Some(exact_amounts) = &split.exact_amounts {
            return self.create_exact(&split, exact_amounts);
        }
        match split.split_type_hint {
            Some(SplitType::Equal) => self.create_equal(&split, &participant_ids),
            Some(SplitType::Exact) => self.start_entering_amounts(&split, participant_ids),
            _ => self.start_choosing_mode(&split, participant_ids),
        }
    }

    fn members_and_usernames(&self, group_id: &GroupId) -> BotResult<(Vec<Member>, Usernames)> {
        members_and_usernames(
            self.member_repository.as_ref(),
            self.platform_directory.as_ref(),
            group_id,
        )
    }

    fn create_equal(&self, split: &NewSplit, participant_ids: &[MemberId]) -> BotResult<()> {
        let shares = resolve_equal_split(split.amount, &split.invoker_id, participant_ids);
        let (members, usernames) = self.members_and_usernames(&split.group_id)?;
        let expense = self.create_expense(split, SplitType::Equal, shares)?;
        self.telegram_api.send_message(
            split.chat_id,
            &format_expense_confirmation(&expense, &members, &usernames),
            None,
        )?;
        Ok(())
    }

    fn create_exact(&self, split: &NewSplit, exact_amounts: &[Cents]) -> BotResult<()> {
        let mut shares: IndexMap<MemberId, Cents> = IndexMap::new();
        for (member_id, amount) in split.mentioned_member_ids.iter().zip(exact_amounts) {
            shares.insert(member_id.clone(), *amount);
        }
        let mentioned_total: Cents = shares.values().sum();
        if mentioned_total > split.amount {
            self.telegram_api.send_message(
                split.chat_id,
                &format!(
                    "The amounts given ({} {}) add up to more than the total ({}).",
                    format_cents(mentioned_total),
                    &split.currency,
                    format_amount(split.amount, &split.currency)
                ),
                None,
            )?;
            return Ok(());
        }
        shares.insert(split.invoker_id.clone(), split.amount - mentioned_total);
        let shares = resolve_exact_split(split.amount, &shares).map_err(|it| BotError::Invalid(it.to_string()))?;
        let (members, usernames) = self.members_and_usernames(&split.group_id)?;
        let expense = self.create_expense(split, SplitType::Exact, shares)?;
        self.telegram_api.send_message(
            split.chat_id,
            &format_expense_confirmation(&expense, &members, &usernames),
            None,
        )?;
        Ok(())
    }

    fn start_entering_amounts(&self, split: &NewSplit, participant_ids: Vec<MemberId>) -> BotResult<()> {
        let (members, usernames) = self.members_and_usernames(&split.group_id)?;
        let name_of = name_of(&members);
        let no_amounts = IndexMap::new();
        let table_message_id = self.telegram_api.send_rich_message(
            split.chat_id,
            &split_amounts_table(&participant_ids, &no_amounts, &name_of, &usernames, &split.currency),
            Some(&split_participant_keyboard(
                &participant_ids,
                &no_amounts,
                &name_of,
                &usernames,
                &split.currency,
            )),
        )?;
        let actions_message_id = self.telegram_api.send_message(
            split.chat_id,
            &split_actions_text(&no_amounts, split.amount, &split.currency),
            Some(&split_actions_keyboard(false)),
        )?;
        let first_participant_id = participant_ids[0].clone();
        let prompt_message_id = send_participant_amount_prompt(
            split.chat_id,
            &first_participant_id,
            &members,
            &usernames,
            self.telegram_api.as_ref(),
        )?;
        let flow = PendingSplit {
            actions_message_id: Some(actions_message_id),
            pending_participant_id: Some(first_participant_id),
            pending_prompt_message_id: Some(prompt_message_id),
            ..self.pending_split(
                split,
                participant_ids,
                table_message_id,
                SplitFlowStage::EnteringAmounts,
            )
        };
        self.split_state_store.set(split.chat_id, &SplitState::Split(flow))
    }

    fn start_choosing_mode(&self, split: &NewSplit, participant_ids: Vec<MemberId>) -> BotResult<()> {
        let prompt_message_id =
            self.telegram_api
                .send_message(split.chat_id, SPLIT_MODE_PROMPT, Some(&split_mode_keyboard()))?;
        let flow = self.pending_split(split, participant_ids, prompt_message_id, SplitFlowStage::ChoosingMode);
        self.split_state_store.set(split.chat_id, &SplitState::Split(flow))
    }

    fn pending_split(
        &self,
        split: &NewSplit,
        participant_ids: Vec<MemberId>,
        prompt_message_id: i64,
        stage: SplitFlowStage,
    ) -> PendingSplit {
        PendingSplit::new(
            split.invoker_id.clone(),
            split.group_id.clone(),
            split.amount,
            &split.currency,
            &split.description,
            participant_ids,
            prompt_message_id,
            stage,
        )
    }

    fn create_expense(&self, split: &NewSplit, split_type: SplitType, shares: Vec<ExpenseShare>) -> BotResult<Expense> {
        create_expense(
            self.expense_repository.as_ref(),
            &split.group_id,
            &split.description,
            split.amount,
            &split.currency,
            &split.invoker_id,
            split_type,
            shares,
        )
    }
}
