use std::rc::Rc;

use learn_core::html::{RankRow, render_rank};
use learn_graph::{ConceptRepository, ConceptStatus, RankedConcept, SqliteConceptRepository};

use super::Learn;
use super::owner::{OwnerCommand, OwnerCommandHandler};
use crate::BotResult;
use crate::api::{InputRichMessage, TelegramApi};

const LONGEST_RANKING: usize = 20;

pub fn command(learn: &Learn) -> OwnerCommandHandler {
    let command = RankCommand {
        concept_repository: SqliteConceptRepository::new(learn.db.clone()),
        telegram_api: learn.telegram_api.clone(),
    };
    Box::new(move |context| command.handle(context))
}

struct RankCommand {
    concept_repository: SqliteConceptRepository,
    telegram_api: Rc<dyn TelegramApi>,
}

impl RankCommand {
    fn handle(&self, command: &OwnerCommand) -> BotResult<()> {
        let rows: Vec<RankRow> = self
            .concept_repository
            .ranked()?
            .into_iter()
            .filter(|it| it.status != ConceptStatus::Skipped)
            .take(LONGEST_RANKING)
            .map(row)
            .collect();
        self.telegram_api
            .send_rich_message(command.chat_id, &InputRichMessage::html(render_rank(&rows)), None)?;
        Ok(())
    }
}

fn row(concept: RankedConcept) -> RankRow {
    RankRow {
        term: concept.term,
        usage: concept.usage,
        connections: concept.connections,
        familiarity: concept.familiarity,
        priority: concept.priority,
    }
}
