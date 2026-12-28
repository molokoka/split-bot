use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize)]
pub struct MinedDay {
    pub day: String,
    pub exchanges: Vec<AskedExchange>,
    pub mentions: Vec<Mention>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AskedExchange {
    pub session_id: String,
    pub project: String,
    pub position: u32,
    pub asked_at: String,
    pub question: String,
    pub answer: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct Mention {
    pub slug: String,
    pub session_id: String,
    pub project: String,
    pub count: u32,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct KnownTerms {
    pub terms: Vec<KnownTerm>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct KnownTerm {
    pub slug: String,
    pub term: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct DistilledDay {
    pub day: String,
    pub concepts: Vec<DistilledConcept>,
    pub mentions: Vec<Mention>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DistilledConcept {
    pub slug: String,
    pub term: String,
    pub definition: String,
    pub example: String,
    pub difficulty: usize,
    pub sightings: Vec<Sighting>,
    pub edges: Vec<Edge>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Sighting {
    pub session_id: String,
    pub project: String,
    pub asked_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Edge {
    pub kind: EdgeKind,
    pub target: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EdgeKind {
    AskedAfter,
}
