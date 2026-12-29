use serde::{Deserialize, Serialize};
use time::Date;

use crate::named;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MinedDay {
    #[serde(with = "crate::day::as_text")]
    pub day: Date,
    pub exchanges: Vec<Exchange>,
    pub mentions: Vec<Mention>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Exchange {
    pub session_id: String,
    pub project: String,
    pub position: u32,
    pub asked_at: String,
    pub question: String,
    pub answer: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mention {
    pub slug: String,
    pub session_id: String,
    pub project: String,
    pub count: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TermList {
    pub terms: Vec<Term>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Term {
    pub slug: String,
    pub term: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DistilledDay {
    #[serde(with = "crate::day::as_text")]
    pub day: Date,
    pub concepts: Vec<DistilledConcept>,
    pub mentions: Vec<Mention>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DistilledConcept {
    pub slug: String,
    pub term: String,
    pub definition: String,
    pub example: String,
    pub difficulty: u32,
    pub sightings: Vec<DistilledSighting>,
    pub edges: Vec<DistilledEdge>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DistilledSighting {
    pub session_id: String,
    pub project: String,
    pub asked_at: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DistilledEdge {
    pub kind: EdgeKind,
    pub target: String,
}

named! {
    #[derive(Serialize, Deserialize)]
    #[serde(rename_all = "snake_case")]
    pub enum EdgeKind {
        AskedAfter => "asked_after",
        PrerequisiteOf => "prerequisite_of",
        ContrastsWith => "contrasts_with",
    }
}
