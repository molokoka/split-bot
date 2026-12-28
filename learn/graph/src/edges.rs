use std::rc::Rc;

use rusqlite::{Connection, params};
use serde::Deserialize;

use crate::GraphResult;
use crate::columns::{collect, named_column};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EdgeKind {
    AskedAfter,
    PrerequisiteOf,
    ContrastsWith,
}

impl EdgeKind {
    pub fn name(self) -> &'static str {
        match self {
            EdgeKind::AskedAfter => "asked_after",
            EdgeKind::PrerequisiteOf => "prerequisite_of",
            EdgeKind::ContrastsWith => "contrasts_with",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        [Self::AskedAfter, Self::PrerequisiteOf, Self::ContrastsWith]
            .into_iter()
            .find(|it| it.name() == name)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edge {
    pub source: String,
    pub target: String,
    pub kind: EdgeKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EdgeDirection {
    Outgoing,
    Incoming,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Neighbour {
    pub slug: String,
    pub term: String,
    pub kind: EdgeKind,
    pub direction: EdgeDirection,
}

pub trait EdgeRepository {
    fn add(&self, edge: &Edge) -> GraphResult<()>;
    fn neighbours(&self, slug: &str) -> GraphResult<Vec<Neighbour>>;
}

pub struct SqliteEdgeRepository {
    db: Rc<Connection>,
}

impl SqliteEdgeRepository {
    pub fn new(db: Rc<Connection>) -> Self {
        Self { db }
    }
}

impl EdgeRepository for SqliteEdgeRepository {
    fn add(&self, edge: &Edge) -> GraphResult<()> {
        self.db.execute(
            "INSERT INTO edge (source, target, kind) VALUES (?, ?, ?) ON CONFLICT DO NOTHING",
            params![edge.source, edge.target, edge.kind.name()],
        )?;
        Ok(())
    }

    fn neighbours(&self, slug: &str) -> GraphResult<Vec<Neighbour>> {
        collect(
            &self.db,
            "SELECT concept.slug, concept.term, edge.kind, TRUE AS outgoing \
             FROM edge INNER JOIN concept ON concept.slug = edge.target WHERE edge.source = ?1 \
             UNION ALL \
             SELECT concept.slug, concept.term, edge.kind, FALSE AS outgoing \
             FROM edge INNER JOIN concept ON concept.slug = edge.source WHERE edge.target = ?1 \
             ORDER BY 1, 3, 4 DESC",
            [slug],
            |row| {
                Ok(Neighbour {
                    slug: row.get(0)?,
                    term: row.get(1)?,
                    kind: named_column(row, 2, EdgeKind::from_name)?,
                    direction: if row.get(3)? {
                        EdgeDirection::Outgoing
                    } else {
                        EdgeDirection::Incoming
                    },
                })
            },
        )
    }
}
