use std::rc::Rc;

use learn_core::schedule::{Placement, Step};
use rusqlite::{Connection, OptionalExtension, Row, params};
use time::Date;

use crate::columns::{collect, day_column, day_to_string, named_column};
use crate::concepts::to_concept;
use crate::{Concept, ConceptStatus, GraphResult};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardKind {
    Recognition,
    Production,
    Contrast,
}

impl CardKind {
    pub fn name(self) -> &'static str {
        match self {
            CardKind::Recognition => "recognition",
            CardKind::Production => "production",
            CardKind::Contrast => "contrast",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        [Self::Recognition, Self::Production, Self::Contrast]
            .into_iter()
            .find(|it| it.name() == name)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewCard {
    pub concept: String,
    pub kind: CardKind,
    pub front: String,
    pub back: String,
    pub placement: Placement,
    pub created_day: Date,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Card {
    pub id: i64,
    pub concept: String,
    pub concept_status: ConceptStatus,
    pub kind: CardKind,
    pub front: String,
    pub back: String,
    pub placement: Placement,
    pub created_day: Date,
}

pub trait CardRepository {
    fn created_on(&self, day: Date) -> GraphResult<usize>;
    fn kept_without_card(&self, kind: CardKind, limit: usize) -> GraphResult<Vec<Concept>>;
    fn add(&self, card: &NewCard) -> GraphResult<i64>;
    fn due(&self, today: Date) -> GraphResult<Vec<Card>>;
    fn find(&self, id: i64) -> GraphResult<Option<Card>>;
}

pub struct SqliteCardRepository {
    db: Rc<Connection>,
}

impl SqliteCardRepository {
    pub fn new(db: Rc<Connection>) -> Self {
        Self { db }
    }
}

const SELECT_CARD: &str = "SELECT card.id, card.concept, concept.status, card.kind, card.front, card.back, \
     card.step, card.due_day, card.created_day \
     FROM card INNER JOIN concept ON concept.slug = card.concept";

fn to_card(row: &Row) -> rusqlite::Result<Card> {
    Ok(Card {
        id: row.get(0)?,
        concept: row.get(1)?,
        concept_status: named_column(row, 2, ConceptStatus::from_name)?,
        kind: named_column(row, 3, CardKind::from_name)?,
        front: row.get(4)?,
        back: row.get(5)?,
        placement: Placement {
            step: step_column(row, 6)?,
            due_day: day_column(row, 7)?,
        },
        created_day: day_column(row, 8)?,
    })
}

fn step_column(row: &Row, column: usize) -> rusqlite::Result<Step> {
    let index: u8 = row.get(column)?;
    Step::from_index(index).ok_or(rusqlite::Error::IntegralValueOutOfRange(column, index.into()))
}

impl CardRepository for SqliteCardRepository {
    fn created_on(&self, day: Date) -> GraphResult<usize> {
        let count: u32 = self.db.query_row(
            "SELECT COUNT(*) FROM card WHERE created_day = ?",
            [day_to_string(day)],
            |row| row.get(0),
        )?;
        Ok(count as usize)
    }

    fn kept_without_card(&self, kind: CardKind, limit: usize) -> GraphResult<Vec<Concept>> {
        collect(
            &self.db,
            "SELECT slug, term, definition, example, difficulty, status, created_day \
             FROM concept_rank INNER JOIN concept ON concept.slug = concept_rank.concept \
             WHERE status = ? AND NOT EXISTS (SELECT 1 FROM card WHERE card.concept = slug AND card.kind = ?) \
             ORDER BY priority DESC, slug LIMIT ?",
            params![
                ConceptStatus::Kept.name(),
                kind.name(),
                i64::try_from(limit).unwrap_or(i64::MAX)
            ],
            to_concept,
        )
    }

    fn add(&self, card: &NewCard) -> GraphResult<i64> {
        self.db.execute(
            "INSERT INTO card (concept, kind, front, back, step, due_day, created_day) VALUES (?, ?, ?, ?, ?, ?, ?)",
            params![
                card.concept,
                card.kind.name(),
                card.front,
                card.back,
                card.placement.step.index(),
                day_to_string(card.placement.due_day),
                day_to_string(card.created_day),
            ],
        )?;
        Ok(self.db.last_insert_rowid())
    }

    fn due(&self, today: Date) -> GraphResult<Vec<Card>> {
        collect(
            &self.db,
            &format!("{SELECT_CARD} WHERE concept.status = ? AND card.due_day <= ? ORDER BY card.due_day, card.id"),
            [ConceptStatus::Kept.name(), &day_to_string(today)],
            to_card,
        )
    }

    fn find(&self, id: i64) -> GraphResult<Option<Card>> {
        Ok(self
            .db
            .query_row(&format!("{SELECT_CARD} WHERE card.id = ?"), [id], to_card)
            .optional()?)
    }
}
