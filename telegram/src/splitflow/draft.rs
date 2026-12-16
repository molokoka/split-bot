use std::rc::Rc;
use std::sync::LazyLock;

use regex::Regex;
use split_core::{MemberRepository, PlatformDirectory};

use super::{
    NewSplit, PendingSplitDraft, SplitDraftField, SplitFlowStarter, SplitState, SplitStateStore,
    known_usernames_excluding, split_draft_prompt_text,
};
use crate::api::TelegramApi;
use crate::commands::{cents, unrecognized_mention};
use crate::decimal::{Decimal, DecimalError};
use crate::identity::{IdentityResolving, PLATFORM};
use crate::parsing::extract_mentions;
use crate::router::ReplyContext;
use crate::text::{kt_is_blank, kt_trim};
use crate::{BotError, BotResult};

static AMOUNT_WITH_OPTIONAL_CURRENCY: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^([0-9]+(?:\.[0-9]+)?)(?:[ \t\n\x0B\x0C\r]+([A-Z]{3}))?$").expect("valid regex"));

pub struct SplitDraftReplyHandler {
    split_state_store: Rc<SplitStateStore>,
    member_repository: Rc<dyn MemberRepository>,
    platform_directory: Rc<dyn PlatformDirectory>,
    telegram_api: Rc<dyn TelegramApi>,
    flow_starter: Rc<SplitFlowStarter>,
    identity_resolver: Rc<dyn IdentityResolving>,
}

impl SplitDraftReplyHandler {
    pub fn new(
        split_state_store: Rc<SplitStateStore>,
        member_repository: Rc<dyn MemberRepository>,
        platform_directory: Rc<dyn PlatformDirectory>,
        telegram_api: Rc<dyn TelegramApi>,
        flow_starter: Rc<SplitFlowStarter>,
        identity_resolver: Rc<dyn IdentityResolving>,
    ) -> Self {
        Self {
            split_state_store,
            member_repository,
            platform_directory,
            telegram_api,
            flow_starter,
            identity_resolver,
        }
    }

    pub fn handle(&self, context: &ReplyContext) -> BotResult<()> {
        let Some(SplitState::Draft(draft)) = self
            .split_state_store
            .find(context.chat_id, context.reply_to_message_id)?
        else {
            return Ok(());
        };
        if context.member_id != draft.invoker_id {
            return Ok(());
        }
        match draft.awaiting {
            SplitDraftField::Description => self.handle_description(context, draft),
            SplitDraftField::Amount => self.handle_amount(context, draft),
            SplitDraftField::Participants => self.handle_participants(context, draft),
        }
    }

    fn say(&self, context: &ReplyContext, text: &str) -> BotResult<()> {
        self.telegram_api.send_message(context.chat_id, text, None)?;
        Ok(())
    }

    fn handle_description(&self, context: &ReplyContext, draft: PendingSplitDraft) -> BotResult<()> {
        let description = kt_trim(&context.text);
        if description.is_empty() {
            return self.say(
                context,
                "That's empty — reply with a short description, e.g. \"dinner\".",
            );
        }
        self.advance(
            context,
            PendingSplitDraft {
                description: Some(description.to_string()),
                ..draft
            },
        )
    }

    fn handle_amount(&self, context: &ReplyContext, draft: PendingSplitDraft) -> BotResult<()> {
        let captures = AMOUNT_WITH_OPTIONAL_CURRENCY.captures(kt_trim(&context.text));
        let amount = captures
            .as_ref()
            .and_then(|it| Decimal::parse_ascii(&it[1]))
            .filter(|it| it.signum() > 0 && it.scale() <= 2);
        let (Some(captures), Some(amount)) = (captures, amount) else {
            return self.say(
                context,
                "That doesn't look like an amount — reply with a positive number with at most 2 decimal places, optionally followed by a currency, e.g. 42.50 or 42.50 EUR.",
            );
        };
        if amount.is_above_cap() {
            return self.say(context, &DecimalError::AboveCap.to_string());
        }
        let currency = captures
            .get(2)
            .map(|it| it.as_str())
            .filter(|it| !kt_is_blank(it))
            .map_or(draft.currency.clone(), str::to_string);
        self.advance(
            context,
            PendingSplitDraft {
                amount: Some(cents(&amount)?),
                currency,
                ..draft
            },
        )
    }

    fn handle_participants(&self, context: &ReplyContext, draft: PendingSplitDraft) -> BotResult<()> {
        let mentions = extract_mentions(&context.text);
        if mentions.is_empty() {
            return self.say(
                context,
                "Mention at least one participant, e.g. <code>@alice @bob</code>.",
            );
        }
        self.advance(
            context,
            PendingSplitDraft {
                mention_usernames: mentions,
                ..draft
            },
        )
    }

    fn advance(&self, context: &ReplyContext, updated: PendingSplitDraft) -> BotResult<()> {
        let next_field = if updated.description.is_none() {
            Some(SplitDraftField::Description)
        } else if updated.amount.is_none() {
            Some(SplitDraftField::Amount)
        } else if updated.mention_usernames.is_empty() {
            Some(SplitDraftField::Participants)
        } else {
            None
        };
        if let Some(next_field) = next_field {
            let known_usernames = if next_field == SplitDraftField::Participants {
                known_usernames_excluding(
                    self.member_repository.as_ref(),
                    self.platform_directory.as_ref(),
                    &updated.group_id,
                    &updated.invoker_id,
                )?
            } else {
                Vec::new()
            };
            let prompt_message_id = self.telegram_api.send_force_reply_prompt(
                context.chat_id,
                &split_draft_prompt_text(next_field, &updated.currency, &known_usernames),
            )?;
            self.split_state_store
                .clear(context.chat_id, &SplitState::Draft(updated.clone()))?;
            let next = PendingSplitDraft {
                awaiting: next_field,
                prompt_message_id,
                ..updated
            };
            return self.split_state_store.set(context.chat_id, &SplitState::Draft(next));
        }

        let mut mentioned_member_ids = Vec::new();
        for username in &updated.mention_usernames {
            let Some(participant_id) = self.platform_directory.find_member_by_username(PLATFORM, username)? else {
                return self.say(context, &unrecognized_mention(username));
            };
            mentioned_member_ids.push(participant_id);
        }
        for participant_id in &mentioned_member_ids {
            self.identity_resolver
                .ensure_group_membership(&updated.group_id, participant_id)?;
        }
        self.split_state_store
            .clear(context.chat_id, &SplitState::Draft(updated.clone()))?;
        let missing = |what: &str| BotError::Invalid(format!("a complete draft has no {what}"));
        self.flow_starter.start(NewSplit {
            chat_id: context.chat_id,
            invoker_id: updated.invoker_id,
            group_id: updated.group_id,
            description: updated.description.ok_or_else(|| missing("description"))?,
            amount: updated.amount.ok_or_else(|| missing("amount"))?,
            currency: updated.currency,
            mentioned_member_ids,
            exact_amounts: updated.exact_amounts,
            split_type_hint: updated.split_type_hint,
        })
    }
}
