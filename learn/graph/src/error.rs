#[derive(Debug, thiserror::Error)]
pub enum GraphError {
    #[error(transparent)]
    Sqlite(#[from] rusqlite::Error),
    #[error("not a distilled day: {0}")]
    Malformed(#[from] serde_json::Error),
    #[error("not a slug: {0:?}")]
    InvalidSlug(String),
    #[error("unknown concept: {0}")]
    UnknownConcept(String),
}

pub type GraphResult<T> = Result<T, GraphError>;
