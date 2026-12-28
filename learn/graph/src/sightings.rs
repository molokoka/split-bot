use std::rc::Rc;

use rusqlite::{Connection, params};
use time::Date;

use crate::GraphResult;
use crate::columns::{collect, day_column, day_to_string, named_column};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SightingKind {
    Asked,
    Mentioned,
}

impl SightingKind {
    pub fn name(self) -> &'static str {
        match self {
            SightingKind::Asked => "asked",
            SightingKind::Mentioned => "mentioned",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        [Self::Asked, Self::Mentioned].into_iter().find(|it| it.name() == name)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sighting {
    pub concept: String,
    pub session_id: String,
    pub project: String,
    pub day: Date,
    pub kind: SightingKind,
    pub count: i64,
}

pub trait SightingRepository {
    fn upsert(&self, sighting: &Sighting) -> GraphResult<()>;
    fn list_by_concept(&self, slug: &str) -> GraphResult<Vec<Sighting>>;
}

pub struct SqliteSightingRepository {
    db: Rc<Connection>,
}

impl SqliteSightingRepository {
    pub fn new(db: Rc<Connection>) -> Self {
        Self { db }
    }
}

impl SightingRepository for SqliteSightingRepository {
    fn upsert(&self, sighting: &Sighting) -> GraphResult<()> {
        self.db.execute(
            "INSERT INTO sighting (concept, session_id, project, day, kind, count) VALUES (?, ?, ?, ?, ?, ?) \
             ON CONFLICT (concept, session_id, day, kind) \
             DO UPDATE SET project = excluded.project, count = excluded.count",
            params![
                sighting.concept,
                sighting.session_id,
                sighting.project,
                day_to_string(sighting.day),
                sighting.kind.name(),
                sighting.count,
            ],
        )?;
        Ok(())
    }

    fn list_by_concept(&self, slug: &str) -> GraphResult<Vec<Sighting>> {
        collect(
            &self.db,
            "SELECT concept, session_id, project, day, kind, count FROM sighting WHERE concept = ? \
             ORDER BY day, session_id, kind",
            [slug],
            |row| {
                Ok(Sighting {
                    concept: row.get(0)?,
                    session_id: row.get(1)?,
                    project: row.get(2)?,
                    day: day_column(row, 3)?,
                    kind: named_column(row, 4, SightingKind::from_name)?,
                    count: row.get(5)?,
                })
            },
        )
    }
}
