use learn_graph::{ConceptRepository, ConceptStatus, RankedConcept, SqliteConceptRepository};

use super::chat::{OwnerChat, OwnerMessage};
use super::view::render_rank;
use super::{Installed, Learn};
use crate::BotResult;

const LONGEST_RANKING: usize = 20;

pub fn install(learn: &Learn, installed: Installed) -> Installed {
    let chat = OwnerChat::new(learn);
    let concept_repository = SqliteConceptRepository::new(learn.db.clone());
    Installed {
        routes: installed
            .routes
            .on_command("rank", Box::new(move |_| send_rank(&chat, &concept_repository))),
        ..installed
    }
}

fn send_rank(chat: &OwnerChat, concept_repository: &dyn ConceptRepository) -> BotResult<()> {
    let shown: Vec<RankedConcept> = concept_repository
        .ranked()?
        .into_iter()
        .filter(|it| it.status != ConceptStatus::Skipped)
        .take(LONGEST_RANKING)
        .collect();
    chat.send(&OwnerMessage {
        about: "the ranking".to_string(),
        html: render_rank(&shown),
        buttons: Vec::new(),
    })?;
    Ok(())
}
