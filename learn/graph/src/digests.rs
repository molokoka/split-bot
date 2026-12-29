use std::rc::Rc;

use rusqlite::{Connection, OptionalExtension, Row, params};
use time::Date;

use crate::columns::{collect, day_to_string};
use crate::concepts::{CONCEPT_COLUMNS, to_concept};
use crate::{Concept, GraphResult};

fn select_entry(condition: &str) -> String {
    format!(
        "SELECT {CONCEPT_COLUMNS}, position, confirmed \
         FROM digest_entry INNER JOIN concept ON concept.slug = digest_entry.concept WHERE {condition}"
    )
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DigestEntry {
    pub position: i64,
    pub concept: Concept,
    pub is_confirmed: bool,
}

pub trait DigestRepository {
    fn list_or_pick(&self, day: Date, size: u32) -> GraphResult<Vec<DigestEntry>>;
    fn find(&self, day: Date, position: i64) -> GraphResult<Option<DigestEntry>>;
    fn confirm(&self, day: Date, position: i64) -> GraphResult<()>;
}

pub struct SqliteDigestRepository {
    db: Rc<Connection>,
}

impl SqliteDigestRepository {
    pub fn new(db: Rc<Connection>) -> Self {
        Self { db }
    }

    fn list(&self, day: Date) -> GraphResult<Vec<DigestEntry>> {
        collect(
            &self.db,
            &select_entry("day = ? ORDER BY position"),
            [day_to_string(day)],
            to_entry,
        )
    }

    fn pick(&self, day: Date, size: u32) -> GraphResult<()> {
        self.db.execute(
            "INSERT INTO digest_entry (day, position, concept, confirmed) \
             SELECT ?, ROW_NUMBER() OVER (ORDER BY priority DESC, slug), slug, 0 \
             FROM concept_rank INNER JOIN concept ON concept.slug = concept_rank.concept \
             WHERE status = 'candidate' \
             AND slug NOT IN (SELECT digest_entry.concept FROM digest_entry WHERE confirmed = 1) \
             ORDER BY priority DESC, slug LIMIT ?",
            params![day_to_string(day), size],
        )?;
        Ok(())
    }
}

fn to_entry(row: &Row) -> rusqlite::Result<DigestEntry> {
    Ok(DigestEntry {
        position: row.get(7)?,
        concept: to_concept(row)?,
        is_confirmed: row.get(8)?,
    })
}

impl DigestRepository for SqliteDigestRepository {
    fn list_or_pick(&self, day: Date, size: u32) -> GraphResult<Vec<DigestEntry>> {
        let stored = self.list(day)?;
        if !stored.is_empty() {
            return Ok(stored);
        }
        self.pick(day, size)?;
        self.list(day)
    }

    fn find(&self, day: Date, position: i64) -> GraphResult<Option<DigestEntry>> {
        Ok(self
            .db
            .query_row(
                &select_entry("day = ? AND position = ?"),
                params![day_to_string(day), position],
                to_entry,
            )
            .optional()?)
    }

    fn confirm(&self, day: Date, position: i64) -> GraphResult<()> {
        self.db.execute(
            "UPDATE digest_entry SET confirmed = 1 WHERE day = ? AND position = ?",
            params![day_to_string(day), position],
        )?;
        Ok(())
    }
}
