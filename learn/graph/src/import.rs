use std::collections::BTreeMap;
use std::rc::Rc;

use learn_core::contracts::DistilledDay;
use rusqlite::{Connection, Transaction, TransactionBehavior};

use crate::{
    Concept, ConceptRepository, ConceptStatus, Edge, EdgeRepository, GraphError, GraphResult, Sighting, SightingKind,
    SightingRepository, SqliteConceptRepository, SqliteEdgeRepository, SqliteSightingRepository,
};

pub fn import_day(db: &Rc<Connection>, day: &DistilledDay) -> GraphResult<()> {
    let concepts = SqliteConceptRepository::new(db.clone());
    let edges = SqliteEdgeRepository::new(db.clone());
    let sightings = SqliteSightingRepository::new(db.clone());
    let require_known = |slug: &str| match concepts.find(slug)? {
        Some(_) => Ok(()),
        None => Err(GraphError::UnknownConcept(slug.to_string())),
    };

    let tx = Transaction::new_unchecked(db, TransactionBehavior::Immediate)?;
    for concept in &day.concepts {
        concepts.add_or_raise_difficulty(&Concept {
            slug: concept.slug.clone(),
            term: concept.term.clone(),
            definition: concept.definition.clone(),
            example: concept.example.clone(),
            difficulty: i64::from(concept.difficulty),
            status: ConceptStatus::Candidate,
            created_day: day.day,
        })?;
    }
    for concept in &day.concepts {
        for edge in &concept.edges {
            require_known(&edge.target)?;
            edges.add(&Edge {
                source: concept.slug.clone(),
                target: edge.target.clone(),
                kind: edge.kind,
            })?;
        }
    }
    for sighting in sightings_of(day) {
        require_known(&sighting.concept)?;
        sightings.upsert(&sighting)?;
    }
    tx.commit()?;
    Ok(())
}

fn sightings_of(day: &DistilledDay) -> Vec<Sighting> {
    let asked = day.concepts.iter().flat_map(|concept| {
        concept
            .sightings
            .iter()
            .map(|it| (&concept.slug, &it.session_id, &it.project, SightingKind::Asked, 1))
    });
    let mentioned = day.mentions.iter().map(|it| {
        (
            &it.slug,
            &it.session_id,
            &it.project,
            SightingKind::Mentioned,
            i64::from(it.count),
        )
    });

    let mut by_key: BTreeMap<_, Sighting> = BTreeMap::new();
    for (concept, session_id, project, kind, count) in asked.chain(mentioned) {
        by_key
            .entry((concept, session_id, kind))
            .and_modify(|it| it.count += count)
            .or_insert_with(|| Sighting {
                concept: concept.clone(),
                session_id: session_id.clone(),
                project: project.clone(),
                day: day.day,
                kind,
                count,
            });
    }
    by_key.into_values().collect()
}
