use std::rc::Rc;

use split_core::{GroupRepository, MemberId, MemberRepository, PlatformDirectory};

use super::{require_group, unrecognized_mention};
use crate::api::TelegramApi;
use crate::decimal::Decimal;
use crate::identity::{IdentityResolving, PLATFORM};
use crate::parsing::{PartialSplitArgs, parse_split_args};
use crate::router::CommandContext;
use crate::splitflow::{
    NewSplit, PendingSplitDraft, SplitDraftField, SplitFlowStarter, SplitState, SplitStateStore,
    known_usernames_excluding, split_draft_prompt_text,
};
use crate::{BotError, BotResult};

pub struct SplitExpenseCommand {
    platform_directory: Rc<dyn PlatformDirectory>,
    group_repository: Rc<dyn GroupRepository>,
    member_repository: Rc<dyn MemberRepository>,
    identity_resolver: Rc<dyn IdentityResolving>,
    telegram_api: Rc<dyn TelegramApi>,
    split_state_store: Rc<SplitStateStore>,
    flow_starter: Rc<SplitFlowStarter>,
}

// What storage's toCents did to an amount on its way in: more than 2 decimals, or too large, fails.
pub fn cents(amount: &Decimal) -> BotResult<split_core::Cents> {
    amount.to_cents().map_err(|it| BotError::Invalid(it.to_string()))
}

impl SplitExpenseCommand {
    pub fn new(
        platform_directory: Rc<dyn PlatformDirectory>,
        group_repository: Rc<dyn GroupRepository>,
        member_repository: Rc<dyn MemberRepository>,
        identity_resolver: Rc<dyn IdentityResolving>,
        telegram_api: Rc<dyn TelegramApi>,
        split_state_store: Rc<SplitStateStore>,
        flow_starter: Rc<SplitFlowStarter>,
    ) -> Self {
        Self {
            platform_directory,
            group_repository,
            member_repository,
            identity_resolver,
            telegram_api,
            split_state_store,
            flow_starter,
        }
    }

    pub fn handle(&self, context: &CommandContext) -> BotResult<()> {
        let group = require_group(self.group_repository.as_ref(), &context.group_id)?;
        let parsed = match parse_split_args(&context.args, &group.default_currency) {
            Ok(parsed) => parsed,
            Err(message) => {
                self.telegram_api.send_message(context.chat_id, &message, None)?;
                return Ok(());
            }
        };

        let mut mentioned_member_ids = Vec::new();
        for username in &parsed.mention_usernames {
            let Some(participant_id) = self.platform_directory.find_member_by_username(PLATFORM, username)? else {
                self.telegram_api
                    .send_message(context.chat_id, &unrecognized_mention(username), None)?;
                return Ok(());
            };
            mentioned_member_ids.push(participant_id);
        }
        let mut participants: Vec<MemberId> = vec![context.member_id.clone()];
        for id in &mentioned_member_ids {
            if !participants.contains(id) {
                participants.push(id.clone());
            }
        }
        for participant_id in &participants {
            self.identity_resolver
                .ensure_group_membership(&context.group_id, participant_id)?;
        }

        let (Some(description), Some(amount), false) =
            (&parsed.description, &parsed.amount, parsed.mention_usernames.is_empty())
        else {
            return self.start_draft(context, &parsed);
        };
        // Kotlin scaled every amount to 2 decimals before starting, failing on anything finer.
        let amount = cents(amount)?;
        let exact_amounts = parsed
            .exact_amounts
            .as_ref()
            .map(|it| it.iter().map(cents).collect())
            .transpose()?;
        self.flow_starter.start(NewSplit {
            chat_id: context.chat_id,
            invoker_id: context.member_id.clone(),
            group_id: context.group_id.clone(),
            description: description.clone(),
            amount,
            currency: parsed.currency.clone(),
            mentioned_member_ids,
            exact_amounts,
            split_type_hint: parsed.split_type_hint,
        })
    }

    fn start_draft(&self, context: &CommandContext, parsed: &PartialSplitArgs) -> BotResult<()> {
        let awaiting = if parsed.description.is_none() {
            SplitDraftField::Description
        } else if parsed.amount.is_none() {
            SplitDraftField::Amount
        } else {
            SplitDraftField::Participants
        };
        let known_usernames = if awaiting == SplitDraftField::Participants {
            known_usernames_excluding(
                self.member_repository.as_ref(),
                self.platform_directory.as_ref(),
                &context.group_id,
                &context.member_id,
            )?
        } else {
            Vec::new()
        };
        let prompt_message_id = self.telegram_api.send_force_reply_prompt(
            context.chat_id,
            &split_draft_prompt_text(awaiting, &parsed.currency, &known_usernames),
        )?;
        // Storing is where Kotlin's toCents failed, so a bad amount still gets its prompt sent first.
        let draft = PendingSplitDraft {
            invoker_id: context.member_id.clone(),
            group_id: context.group_id.clone(),
            split_type_hint: parsed.split_type_hint,
            description: parsed.description.clone(),
            amount: parsed.amount.as_ref().map(cents).transpose()?,
            currency: parsed.currency.clone(),
            mention_usernames: parsed.mention_usernames.clone(),
            exact_amounts: parsed
                .exact_amounts
                .as_ref()
                .map(|it| it.iter().map(cents).collect())
                .transpose()?,
            awaiting,
            prompt_message_id,
        };
        self.split_state_store.set(context.chat_id, &SplitState::Draft(draft))
    }
}
