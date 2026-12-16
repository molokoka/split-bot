use std::rc::Rc;

use indexmap::IndexMap;
use rusqlite::{Connection, Row, params};
use split_core::{Cents, GroupId, MemberId, RepositoryResult};

use crate::json_columns::{decode_amounts_by_member_id, decode_longs, decode_strings, encode};
use crate::repositories::{OrRepositoryError, collect, single_or_none};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SplitFlowStateType {
    Draft,
    Split,
}

impl SplitFlowStateType {
    fn name(self) -> &'static str {
        match self {
            SplitFlowStateType::Draft => "DRAFT",
            SplitFlowStateType::Split => "SPLIT",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SplitFlowStateRow {
    pub chat_id: i64,
    pub group_id: GroupId,
    pub state_type: SplitFlowStateType,
    pub invoker_id: MemberId,
    pub prompt_message_id: i64,
    pub description: Option<String>,
    pub amount: Option<Cents>,
    pub currency: Option<String>,
    pub awaiting: Option<String>,
    pub split_type_hint: Option<String>,
    pub mention_usernames: Option<Vec<String>>,
    pub exact_amounts: Option<Vec<Cents>>,
    pub stage: Option<String>,
    pub participant_ids: Option<Vec<MemberId>>,
    pub amounts_entered: Option<IndexMap<MemberId, Cents>>,
    pub actions_message_id: Option<i64>,
    pub pending_participant_id: Option<MemberId>,
    pub pending_prompt_message_id: Option<i64>,
    pub pending_is_auto_advance: Option<bool>,
}

impl SplitFlowStateRow {
    pub fn new(
        chat_id: i64,
        group_id: GroupId,
        state_type: SplitFlowStateType,
        invoker_id: MemberId,
        prompt_message_id: i64,
    ) -> Self {
        Self {
            chat_id,
            group_id,
            state_type,
            invoker_id,
            prompt_message_id,
            description: None,
            amount: None,
            currency: None,
            awaiting: None,
            split_type_hint: None,
            mention_usernames: None,
            exact_amounts: None,
            stage: None,
            participant_ids: None,
            amounts_entered: None,
            actions_message_id: None,
            pending_participant_id: None,
            pending_prompt_message_id: None,
            pending_is_auto_advance: None,
        }
    }
}

pub trait SplitFlowStateRepository {
    fn upsert(&self, row: &SplitFlowStateRow) -> RepositoryResult<()>;
    fn find_by_chat_and_message(&self, chat_id: i64, message_id: i64) -> RepositoryResult<Option<SplitFlowStateRow>>;
    fn list_by_chat(&self, chat_id: i64) -> RepositoryResult<Vec<SplitFlowStateRow>>;
    fn delete(&self, chat_id: i64, prompt_message_id: i64) -> RepositoryResult<()>;
    fn list_splits_by_group(&self, group_id: &GroupId) -> RepositoryResult<Vec<SplitFlowStateRow>>;
}

pub struct SqliteSplitFlowStateRepository {
    db: Rc<Connection>,
}

impl SqliteSplitFlowStateRepository {
    pub fn new(db: Rc<Connection>) -> Self {
        Self { db }
    }
}

const COLUMNS: &str = "split_flow_state.chat_id, split_flow_state.prompt_message_id, split_flow_state.group_id, split_flow_state.state_type, split_flow_state.invoker_id, split_flow_state.description, split_flow_state.amount_cents, split_flow_state.currency, split_flow_state.awaiting, split_flow_state.split_type_hint, split_flow_state.mention_usernames, split_flow_state.exact_amounts, split_flow_state.stage, split_flow_state.participant_ids, split_flow_state.amounts_entered, split_flow_state.actions_message_id, split_flow_state.pending_participant_id, split_flow_state.pending_prompt_message_id, split_flow_state.pending_is_auto_advance";

fn conversion(column: usize, error: impl std::error::Error + Send + Sync + 'static) -> rusqlite::Error {
    rusqlite::Error::FromSqlConversionFailure(column, rusqlite::types::Type::Text, Box::new(error))
}

fn to_row(row: &Row) -> rusqlite::Result<SplitFlowStateRow> {
    let state_type: String = row.get(3)?;
    let state_type = match state_type.as_str() {
        "DRAFT" => SplitFlowStateType::Draft,
        "SPLIT" => SplitFlowStateType::Split,
        other => {
            return Err(conversion(
                3,
                std::io::Error::other(format!("unknown state type {other}")),
            ));
        }
    };
    let json = |column: usize| row.get::<_, Option<String>>(column);
    Ok(SplitFlowStateRow {
        chat_id: row.get(0)?,
        prompt_message_id: row.get(1)?,
        group_id: GroupId::new(row.get::<_, String>(2)?),
        state_type,
        invoker_id: MemberId::new(row.get::<_, String>(4)?),
        description: row.get(5)?,
        amount: row.get(6)?,
        currency: row.get(7)?,
        awaiting: row.get(8)?,
        split_type_hint: row.get(9)?,
        mention_usernames: json(10)?
            .map(|it| decode_strings(&it))
            .transpose()
            .map_err(|e| conversion(10, e))?,
        exact_amounts: json(11)?
            .map(|it| decode_longs(&it))
            .transpose()
            .map_err(|e| conversion(11, e))?,
        stage: row.get(12)?,
        participant_ids: json(13)?
            .map(|it| decode_strings(&it).map(|ids| ids.into_iter().map(MemberId::new).collect()))
            .transpose()
            .map_err(|e| conversion(13, e))?,
        amounts_entered: json(14)?
            .map(|it| {
                decode_amounts_by_member_id(&it)
                    .map(|map| map.into_iter().map(|(k, v)| (MemberId::new(k), v)).collect())
            })
            .transpose()
            .map_err(|e| conversion(14, e))?,
        actions_message_id: row.get(15)?,
        pending_participant_id: row.get::<_, Option<String>>(16)?.map(MemberId::new),
        pending_prompt_message_id: row.get(17)?,
        pending_is_auto_advance: row.get(18)?,
    })
}

impl SplitFlowStateRepository for SqliteSplitFlowStateRepository {
    fn upsert(&self, row: &SplitFlowStateRow) -> RepositoryResult<()> {
        let mention_usernames = row.mention_usernames.as_ref().map(encode);
        let exact_amounts = row.exact_amounts.as_ref().map(encode);
        let participant_ids = row
            .participant_ids
            .as_ref()
            .map(|ids| encode(&ids.iter().map(MemberId::value).collect::<Vec<_>>()));
        let amounts_entered = row
            .amounts_entered
            .as_ref()
            .map(|map| encode(&map.iter().map(|(k, v)| (k.value(), *v)).collect::<IndexMap<_, _>>()));
        let values = params![
            row.chat_id,
            row.prompt_message_id,
            row.group_id.value(),
            row.state_type.name(),
            row.invoker_id.value(),
            row.description,
            row.amount,
            row.currency,
            row.awaiting,
            row.split_type_hint,
            mention_usernames,
            exact_amounts,
            row.stage,
            participant_ids,
            amounts_entered,
            row.actions_message_id,
            row.pending_participant_id.as_ref().map(MemberId::value),
            row.pending_prompt_message_id,
            row.pending_is_auto_advance,
        ];
        let tx = self.db.unchecked_transaction().repo()?;
        let updated = tx
            .execute(
                "UPDATE split_flow_state SET chat_id=?1, prompt_message_id=?2, group_id=?3, state_type=?4, invoker_id=?5, description=?6, amount_cents=?7, currency=?8, awaiting=?9, split_type_hint=?10, mention_usernames=?11, exact_amounts=?12, stage=?13, participant_ids=?14, amounts_entered=?15, actions_message_id=?16, pending_participant_id=?17, pending_prompt_message_id=?18, pending_is_auto_advance=?19 WHERE (split_flow_state.chat_id = ?1) AND (split_flow_state.prompt_message_id = ?2)",
                values,
            )
            .repo()?;
        if updated == 0 {
            tx.execute(
                "INSERT INTO split_flow_state (chat_id, prompt_message_id, group_id, state_type, invoker_id, description, amount_cents, currency, awaiting, split_type_hint, mention_usernames, exact_amounts, stage, participant_ids, amounts_entered, actions_message_id, pending_participant_id, pending_prompt_message_id, pending_is_auto_advance) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19)",
                values,
            )
            .repo()?;
        }
        tx.commit().repo()
    }

    fn find_by_chat_and_message(&self, chat_id: i64, message_id: i64) -> RepositoryResult<Option<SplitFlowStateRow>> {
        let rows = collect(
            &self.db,
            &format!(
                "SELECT {COLUMNS} FROM split_flow_state WHERE (split_flow_state.chat_id = ?1) AND (((split_flow_state.prompt_message_id = ?2) OR (split_flow_state.actions_message_id = ?2)) OR (split_flow_state.pending_prompt_message_id = ?2))"
            ),
            params![chat_id, message_id],
            to_row,
        )?;
        Ok(single_or_none(rows))
    }

    fn list_by_chat(&self, chat_id: i64) -> RepositoryResult<Vec<SplitFlowStateRow>> {
        collect(
            &self.db,
            &format!("SELECT {COLUMNS} FROM split_flow_state WHERE split_flow_state.chat_id = ?"),
            [chat_id],
            to_row,
        )
    }

    fn delete(&self, chat_id: i64, prompt_message_id: i64) -> RepositoryResult<()> {
        self.db
            .execute(
                "DELETE FROM split_flow_state WHERE (split_flow_state.chat_id = ?) AND (split_flow_state.prompt_message_id = ?)",
                params![chat_id, prompt_message_id],
            )
            .repo()?;
        Ok(())
    }

    fn list_splits_by_group(&self, group_id: &GroupId) -> RepositoryResult<Vec<SplitFlowStateRow>> {
        collect(
            &self.db,
            &format!(
                "SELECT {COLUMNS} FROM split_flow_state WHERE (split_flow_state.group_id = ?) AND (split_flow_state.state_type = ?)"
            ),
            params![group_id.value(), SplitFlowStateType::Split.name()],
            to_row,
        )
    }
}
