use serde::{Deserialize, Deserializer};
use time::Date;

use crate::columns::parse_day;
use crate::{EdgeKind, GraphError, GraphResult};

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct DistilledDay {
    #[serde(deserialize_with = "day")]
    pub day: Date,
    pub concepts: Vec<DistilledConcept>,
    pub mentions: Vec<Mention>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct DistilledConcept {
    pub slug: String,
    pub term: String,
    pub definition: String,
    pub example: String,
    pub difficulty: i64,
    pub sightings: Vec<DistilledSighting>,
    pub edges: Vec<DistilledEdge>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct DistilledSighting {
    pub session_id: String,
    pub project: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct DistilledEdge {
    pub kind: EdgeKind,
    pub target: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Mention {
    pub slug: String,
    pub session_id: String,
    pub project: String,
    pub count: i64,
}

impl DistilledDay {
    pub fn from_json(text: &str) -> GraphResult<Self> {
        let day: Self = serde_json::from_str(text)?;
        match day.concepts.iter().find(|it| !is_slug(&it.slug)) {
            Some(concept) => Err(GraphError::InvalidSlug(concept.slug.clone())),
            None => Ok(day),
        }
    }
}

fn is_slug(text: &str) -> bool {
    text.split('-').all(|part| {
        !part.is_empty()
            && part
                .chars()
                .all(|char| char.is_ascii_lowercase() || char.is_ascii_digit())
    })
}

fn day<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Date, D::Error> {
    parse_day(&String::deserialize(deserializer)?).map_err(serde::de::Error::custom)
}
