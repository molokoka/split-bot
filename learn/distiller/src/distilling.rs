use std::collections::HashMap;

use thiserror::Error;

use crate::claude::{LanguageModel, ModelError};
use crate::contracts::{AskedExchange, DistilledConcept, DistilledDay, Edge, EdgeKind, KnownTerms, MinedDay, Sighting};
use crate::prompt::prompt_for;
use crate::response::{DescribedConcept, Response};

#[derive(Debug, Error)]
pub enum DistillError {
    #[error(transparent)]
    Model(#[from] ModelError),
    #[error("invalid response from the model: {reason}\n--- response ---\n{response}")]
    InvalidResponse { reason: String, response: String },
}

pub fn distill(mined: &MinedDay, known: &KnownTerms, model: &dyn LanguageModel) -> Result<DistilledDay, DistillError> {
    let concepts = if mined.exchanges.is_empty() {
        Vec::new()
    } else {
        let response = model.complete(&prompt_for(mined, known))?;
        concepts_from(&response, &mined.exchanges, known)
            .map_err(|reason| DistillError::InvalidResponse { reason, response })?
    };
    Ok(DistilledDay {
        day: mined.day.clone(),
        concepts,
        mentions: mined.mentions.clone(),
    })
}

fn concepts_from(
    response: &str,
    exchanges: &[AskedExchange],
    known: &KnownTerms,
) -> Result<Vec<DistilledConcept>, String> {
    let response = Response::parse(response)?;
    let described_slugs = response.slugs_by_exchange(exchanges.len())?;
    let final_slugs: HashMap<&str, &str> = response
        .concepts
        .iter()
        .rev()
        .map(|concept| (concept.slug.as_str(), settled_slug(concept, known)))
        .collect();
    let slugs: Vec<Option<&str>> = described_slugs
        .into_iter()
        .map(|slug| slug.map(|slug| final_slugs[slug]))
        .collect();

    let mut concepts: Vec<DistilledConcept> = Vec::new();
    for described in &response.concepts {
        let slug = final_slugs[described.slug.as_str()];
        if concepts.iter().any(|concept| concept.slug == slug) {
            continue;
        }
        let sightings = sightings_of(slug, exchanges, &slugs);
        concepts.push(DistilledConcept {
            slug: slug.to_string(),
            term: described.term.clone(),
            definition: described.definition.clone(),
            example: described.example.clone(),
            difficulty: sightings.len(),
            sightings,
            edges: asked_after_edges(slug, exchanges, &slugs),
        });
    }
    Ok(concepts)
}

fn settled_slug<'a>(concept: &'a DescribedConcept, known: &'a KnownTerms) -> &'a str {
    if known.terms.iter().any(|term| term.slug == concept.slug) {
        return &concept.slug;
    }
    let spelling = plain_spelling(&concept.term);
    known
        .terms
        .iter()
        .find(|term| plain_spelling(&term.term) == spelling)
        .map_or(&concept.slug, |term| &term.slug)
}

fn plain_spelling(term: &str) -> String {
    term.to_lowercase()
        .split(|char: char| char.is_whitespace() || char == '-' || char == '_')
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn sightings_of(slug: &str, exchanges: &[AskedExchange], slugs: &[Option<&str>]) -> Vec<Sighting> {
    exchanges
        .iter()
        .zip(slugs)
        .filter(|(_, exchange_slug)| **exchange_slug == Some(slug))
        .map(|(exchange, _)| Sighting {
            session_id: exchange.session_id.clone(),
            project: exchange.project.clone(),
            asked_at: exchange.asked_at.clone(),
        })
        .collect()
}

fn asked_after_edges(slug: &str, exchanges: &[AskedExchange], slugs: &[Option<&str>]) -> Vec<Edge> {
    let slug_at: HashMap<(&str, u32), &str> = exchanges
        .iter()
        .zip(slugs)
        .filter_map(|(exchange, slug)| slug.map(|slug| ((exchange.session_id.as_str(), exchange.position), slug)))
        .collect();
    let mut edges: Vec<Edge> = Vec::new();
    for (exchange, _) in exchanges.iter().zip(slugs).filter(|(_, s)| **s == Some(slug)) {
        let previous = exchange
            .position
            .checked_sub(1)
            .and_then(|position| slug_at.get(&(exchange.session_id.as_str(), position)));
        if let Some(target) = previous.filter(|target| **target != slug) {
            let edge = Edge {
                kind: EdgeKind::AskedAfter,
                target: target.to_string(),
            };
            if !edges.contains(&edge) {
                edges.push(edge);
            }
        }
    }
    edges
}
