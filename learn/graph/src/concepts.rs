use std::rc::Rc;

use learn_core::contracts::Term;
use learn_core::named;
use rusqlite::{Connection, OptionalExtension, Row, params};
use time::Date;

use crate::columns::{collect, day_column, day_to_string, named_column};
use crate::{GraphError, GraphResult};

named! {
    pub enum ConceptStatus {
        Candidate => "candidate",
        Kept => "kept",
        Skipped => "skipped",
        Known => "known",
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Concept {
    pub slug: String,
    pub term: String,
    pub definition: String,
    pub example: String,
    pub difficulty: i64,
    pub status: ConceptStatus,
    pub created_day: Date,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RankedConcept {
    pub slug: String,
    pub term: String,
    pub status: ConceptStatus,
    pub usage: i64,
    pub projects: i64,
    pub days: i64,
    pub connections: i64,
    pub familiarity: f64,
    pub priority: f64,
}

pub trait ConceptRepository {
    fn add_or_raise_difficulty(&self, concept: &Concept) -> GraphResult<()>;
    fn find(&self, slug: &str) -> GraphResult<Option<Concept>>;
    fn set_status(&self, slug: &str, status: ConceptStatus) -> GraphResult<()>;
    fn terms(&self) -> GraphResult<Vec<Term>>;
    fn ranked(&self) -> GraphResult<Vec<RankedConcept>>;
}

pub struct SqliteConceptRepository {
    db: Rc<Connection>,
}

impl SqliteConceptRepository {
    pub fn new(db: Rc<Connection>) -> Self {
        Self { db }
    }
}

pub(crate) const CONCEPT_COLUMNS: &str = "slug, term, definition, example, difficulty, status, created_day";

pub(crate) fn to_concept(row: &Row) -> rusqlite::Result<Concept> {
    Ok(Concept {
        slug: row.get(0)?,
        term: row.get(1)?,
        definition: row.get(2)?,
        example: row.get(3)?,
        difficulty: row.get(4)?,
        status: named_column(row, 5, ConceptStatus::from_name)?,
        created_day: day_column(row, 6)?,
    })
}

impl ConceptRepository for SqliteConceptRepository {
    fn add_or_raise_difficulty(&self, concept: &Concept) -> GraphResult<()> {
        self.db.execute(
            "INSERT INTO concept (slug, term, definition, example, difficulty, status, created_day) \
             VALUES (?, ?, ?, ?, ?, ?, ?) \
             ON CONFLICT (slug) DO UPDATE SET difficulty = MAX(difficulty, excluded.difficulty)",
            params![
                concept.slug,
                concept.term,
                concept.definition,
                concept.example,
                concept.difficulty,
                concept.status.name(),
                day_to_string(concept.created_day),
            ],
        )?;
        Ok(())
    }

    fn find(&self, slug: &str) -> GraphResult<Option<Concept>> {
        Ok(self
            .db
            .query_row(
                &format!("SELECT {CONCEPT_COLUMNS} FROM concept WHERE slug = ?"),
                [slug],
                to_concept,
            )
            .optional()?)
    }

    fn set_status(&self, slug: &str, status: ConceptStatus) -> GraphResult<()> {
        let updated = self
            .db
            .execute("UPDATE concept SET status = ? WHERE slug = ?", [status.name(), slug])?;
        if updated == 0 {
            return Err(GraphError::UnknownConcept(slug.to_string()));
        }
        Ok(())
    }

    fn terms(&self) -> GraphResult<Vec<Term>> {
        collect(&self.db, "SELECT slug, term FROM concept ORDER BY slug", [], |row| {
            Ok(Term {
                slug: row.get(0)?,
                term: row.get(1)?,
            })
        })
    }

    fn ranked(&self) -> GraphResult<Vec<RankedConcept>> {
        collect(
            &self.db,
            "SELECT slug, term, status, usage, projects, days, connections, familiarity, priority \
             FROM concept_rank INNER JOIN concept ON concept.slug = concept_rank.concept \
             ORDER BY priority DESC, slug",
            [],
            |row| {
                Ok(RankedConcept {
                    slug: row.get(0)?,
                    term: row.get(1)?,
                    status: named_column(row, 2, ConceptStatus::from_name)?,
                    usage: row.get(3)?,
                    projects: row.get(4)?,
                    days: row.get(5)?,
                    connections: row.get(6)?,
                    familiarity: row.get(7)?,
                    priority: row.get(8)?,
                })
            },
        )
    }
}
