use std::rc::Rc;

use learn_core::schedule::{Grade, Placement};
use rusqlite::{Connection, OptionalExtension, Row, Transaction, TransactionBehavior, params};
use time::format_description::well_known::Rfc3339;
use time::{OffsetDateTime, UtcOffset};

use crate::columns::{conversion, day_to_string, named_column};
use crate::{ConceptStatus, GraphResult};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Review {
    pub card: i64,
    pub reviewed_at: OffsetDateTime,
    pub grade: Grade,
}

pub trait ReviewRepository {
    fn record(&self, review: &Review, placement: Placement) -> GraphResult<bool>;
    fn latest(&self, card: i64) -> GraphResult<Option<Review>>;
}

pub struct SqliteReviewRepository {
    db: Rc<Connection>,
}

impl SqliteReviewRepository {
    pub fn new(db: Rc<Connection>) -> Self {
        Self { db }
    }
}

fn to_review(row: &Row) -> rusqlite::Result<Review> {
    Ok(Review {
        card: row.get(0)?,
        reviewed_at: instant_column(row, 1)?,
        grade: named_column(row, 2, Grade::from_name)?,
    })
}

fn instant_column(row: &Row, column: usize) -> rusqlite::Result<OffsetDateTime> {
    let text: String = row.get(column)?;
    OffsetDateTime::parse(&text, &Rfc3339).map_err(|_| conversion(column, format!("not an instant: {text}")))
}

impl ReviewRepository for SqliteReviewRepository {
    fn record(&self, review: &Review, placement: Placement) -> GraphResult<bool> {
        let reviewed_at = review.reviewed_at.to_offset(UtcOffset::UTC);
        let instant = reviewed_at
            .format(&Rfc3339)
            .expect("a UTC instant always has an RFC 3339 form");
        let tx = Transaction::new_unchecked(&self.db, TransactionBehavior::Immediate)?;
        let stored = tx.execute(
            "INSERT INTO review (card, reviewed_at, grade) \
             SELECT card.id, ?, ? FROM card INNER JOIN concept ON concept.slug = card.concept \
             WHERE card.id = ? AND card.due_day <= ? AND concept.status = ?",
            params![
                instant,
                review.grade.name(),
                review.card,
                day_to_string(reviewed_at.date()),
                ConceptStatus::Kept.name(),
            ],
        )?;
        if stored == 0 {
            return Ok(false);
        }
        tx.execute(
            "UPDATE card SET step = ?, due_day = ? WHERE id = ?",
            params![placement.step.index(), day_to_string(placement.due_day), review.card],
        )?;
        tx.commit()?;
        Ok(true)
    }

    fn latest(&self, card: i64) -> GraphResult<Option<Review>> {
        Ok(self
            .db
            .query_row(
                "SELECT card, reviewed_at, grade FROM review WHERE card = ? ORDER BY id DESC LIMIT 1",
                [card],
                to_review,
            )
            .optional()?)
    }
}
