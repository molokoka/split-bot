use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct MinedDay {
    pub day: String,
    pub exchanges: Vec<Exchange>,
    pub mentions: Vec<Mention>,
}

#[derive(Debug, Serialize)]
pub struct Exchange {
    pub session_id: String,
    pub project: String,
    pub position: usize,
    pub asked_at: String,
    pub question: String,
    pub answer: String,
}

#[derive(Debug, Serialize)]
pub struct Mention {
    pub slug: String,
    pub session_id: String,
    pub project: String,
    pub count: usize,
}
