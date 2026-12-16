use std::rc::Rc;

use indexmap::IndexMap;
use split_core::{Cents, GroupId, MemberId, SplitType};
use split_storage::{SplitFlowStateRepository, SplitFlowStateRow, SplitFlowStateType};

use crate::{BotError, BotResult};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SplitDraftField {
    Description,
    Amount,
    Participants,
}

impl SplitDraftField {
    pub fn name(self) -> &'static str {
        match self {
            SplitDraftField::Description => "DESCRIPTION",
            SplitDraftField::Amount => "AMOUNT",
            SplitDraftField::Participants => "PARTICIPANTS",
        }
    }

    fn from_name(name: &str) -> BotResult<Self> {
        match name {
            "DESCRIPTION" => Ok(SplitDraftField::Description),
            "AMOUNT" => Ok(SplitDraftField::Amount),
            "PARTICIPANTS" => Ok(SplitDraftField::Participants),
            other => Err(no_enum_constant("SplitDraftField", other)),
        }
    }
}

// Kotlin's Enum.valueOf failure message.
fn no_enum_constant(enum_name: &str, value: &str) -> BotError {
    BotError::Invalid(format!("No enum constant split.telegram.splitflow.{enum_name}.{value}"))
}

fn missing(what: &str) -> BotError {
    BotError::Invalid(what.to_string())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PendingSplitDraft {
    pub invoker_id: MemberId,
    pub group_id: GroupId,
    pub split_type_hint: Option<SplitType>,
    pub description: Option<String>,
    pub amount: Option<Cents>,
    pub currency: String,
    pub mention_usernames: Vec<String>,
    pub exact_amounts: Option<Vec<Cents>>,
    pub awaiting: SplitDraftField,
    pub prompt_message_id: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SplitFlowStage {
    ChoosingMode,
    EnteringAmounts,
}

impl SplitFlowStage {
    pub fn name(self) -> &'static str {
        match self {
            SplitFlowStage::ChoosingMode => "CHOOSING_MODE",
            SplitFlowStage::EnteringAmounts => "ENTERING_AMOUNTS",
        }
    }

    fn from_name(name: &str) -> BotResult<Self> {
        match name {
            "CHOOSING_MODE" => Ok(SplitFlowStage::ChoosingMode),
            "ENTERING_AMOUNTS" => Ok(SplitFlowStage::EnteringAmounts),
            other => Err(no_enum_constant("SplitFlowStage", other)),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PendingSplit {
    pub invoker_id: MemberId,
    pub group_id: GroupId,
    pub amount: Cents,
    pub currency: String,
    pub description: String,
    pub participant_ids: Vec<MemberId>,
    pub prompt_message_id: i64,
    pub stage: SplitFlowStage,
    pub actions_message_id: Option<i64>,
    pub amounts_entered: IndexMap<MemberId, Cents>,
    pub pending_participant_id: Option<MemberId>,
    pub pending_prompt_message_id: Option<i64>,
    pub pending_is_auto_advance: bool,
}

impl PendingSplit {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        invoker_id: MemberId,
        group_id: GroupId,
        amount: Cents,
        currency: &str,
        description: &str,
        participant_ids: Vec<MemberId>,
        prompt_message_id: i64,
        stage: SplitFlowStage,
    ) -> Self {
        Self {
            invoker_id,
            group_id,
            amount,
            currency: currency.to_string(),
            description: description.to_string(),
            participant_ids,
            prompt_message_id,
            stage,
            actions_message_id: None,
            amounts_entered: IndexMap::new(),
            pending_participant_id: None,
            pending_prompt_message_id: None,
            pending_is_auto_advance: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SplitState {
    Draft(PendingSplitDraft),
    Split(PendingSplit),
}

impl SplitState {
    pub fn prompt_message_id(&self) -> i64 {
        match self {
            SplitState::Draft(draft) => draft.prompt_message_id,
            SplitState::Split(flow) => flow.prompt_message_id,
        }
    }

    fn from_row(row: SplitFlowStateRow) -> BotResult<SplitState> {
        Ok(match row.state_type {
            SplitFlowStateType::Draft => SplitState::Draft(PendingSplitDraft {
                invoker_id: row.invoker_id,
                group_id: row.group_id,
                split_type_hint: row
                    .split_type_hint
                    .map(|it| {
                        SplitType::from_name(&it)
                            .ok_or_else(|| BotError::Invalid(format!("No enum constant split.core.SplitType.{it}")))
                    })
                    .transpose()?,
                description: row.description,
                amount: row.amount,
                currency: row.currency.ok_or_else(|| missing("DRAFT row missing currency"))?,
                mention_usernames: row.mention_usernames.unwrap_or_default(),
                exact_amounts: row.exact_amounts,
                awaiting: SplitDraftField::from_name(
                    &row.awaiting.ok_or_else(|| missing("DRAFT row missing awaiting"))?,
                )?,
                prompt_message_id: row.prompt_message_id,
            }),
            SplitFlowStateType::Split => SplitState::Split(PendingSplit {
                invoker_id: row.invoker_id,
                group_id: row.group_id,
                amount: row.amount.ok_or_else(|| missing("SPLIT row missing amount"))?,
                currency: row.currency.ok_or_else(|| missing("SPLIT row missing currency"))?,
                description: row
                    .description
                    .ok_or_else(|| missing("SPLIT row missing description"))?,
                participant_ids: row.participant_ids.unwrap_or_default(),
                prompt_message_id: row.prompt_message_id,
                stage: SplitFlowStage::from_name(&row.stage.ok_or_else(|| missing("SPLIT row missing stage"))?)?,
                actions_message_id: row.actions_message_id,
                amounts_entered: row.amounts_entered.unwrap_or_default(),
                pending_participant_id: row.pending_participant_id,
                pending_prompt_message_id: row.pending_prompt_message_id,
                pending_is_auto_advance: row.pending_is_auto_advance.unwrap_or(true),
            }),
        })
    }

    fn to_row(&self, chat_id: i64) -> SplitFlowStateRow {
        match self {
            SplitState::Draft(draft) => SplitFlowStateRow {
                description: draft.description.clone(),
                amount: draft.amount,
                currency: Some(draft.currency.clone()),
                awaiting: Some(draft.awaiting.name().to_string()),
                split_type_hint: draft.split_type_hint.map(|it| it.name().to_string()),
                mention_usernames: Some(draft.mention_usernames.clone()),
                exact_amounts: draft.exact_amounts.clone(),
                ..SplitFlowStateRow::new(
                    chat_id,
                    draft.group_id.clone(),
                    SplitFlowStateType::Draft,
                    draft.invoker_id.clone(),
                    draft.prompt_message_id,
                )
            },
            SplitState::Split(flow) => SplitFlowStateRow {
                description: Some(flow.description.clone()),
                amount: Some(flow.amount),
                currency: Some(flow.currency.clone()),
                stage: Some(flow.stage.name().to_string()),
                participant_ids: Some(flow.participant_ids.clone()),
                amounts_entered: Some(flow.amounts_entered.clone()),
                actions_message_id: flow.actions_message_id,
                pending_participant_id: flow.pending_participant_id.clone(),
                pending_prompt_message_id: flow.pending_prompt_message_id,
                pending_is_auto_advance: Some(flow.pending_is_auto_advance),
                ..SplitFlowStateRow::new(
                    chat_id,
                    flow.group_id.clone(),
                    SplitFlowStateType::Split,
                    flow.invoker_id.clone(),
                    flow.prompt_message_id,
                )
            },
        }
    }
}

pub struct SplitStateStore {
    repository: Rc<dyn SplitFlowStateRepository>,
}

impl SplitStateStore {
    pub fn new(repository: Rc<dyn SplitFlowStateRepository>) -> Self {
        Self { repository }
    }

    pub fn find(&self, chat_id: i64, message_id: i64) -> BotResult<Option<SplitState>> {
        self.repository
            .find_by_chat_and_message(chat_id, message_id)?
            .map(SplitState::from_row)
            .transpose()
    }

    pub fn set(&self, chat_id: i64, state: &SplitState) -> BotResult<()> {
        Ok(self.repository.upsert(&state.to_row(chat_id))?)
    }

    pub fn clear(&self, chat_id: i64, state: &SplitState) -> BotResult<()> {
        Ok(self.repository.delete(chat_id, state.prompt_message_id())?)
    }

    // Every open flow and draft in the chat; production code always has a message id to look up by instead.
    pub fn list_all(&self, chat_id: i64) -> BotResult<Vec<SplitState>> {
        self.repository
            .list_by_chat(chat_id)?
            .into_iter()
            .map(SplitState::from_row)
            .collect()
    }

    pub fn list_open_splits(&self, group_id: &GroupId) -> BotResult<Vec<PendingSplit>> {
        let mut open = Vec::new();
        for row in self.repository.list_splits_by_group(group_id)? {
            match SplitState::from_row(row)? {
                SplitState::Split(flow) if flow.stage == SplitFlowStage::EnteringAmounts => open.push(flow),
                SplitState::Split(_) => {}
                SplitState::Draft(_) => return Err(BotError::Invalid("a DRAFT row listed as a SPLIT".to_string())),
            }
        }
        Ok(open)
    }
}
