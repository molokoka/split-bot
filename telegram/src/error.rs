use split_core::RepositoryError;

use crate::api::ApiError;

#[derive(Debug, thiserror::Error)]
pub enum BotError {
    #[error(transparent)]
    Repository(#[from] RepositoryError),
    #[error(transparent)]
    Api(#[from] ApiError),
    // Kotlin's error()/require() failures: a broken invariant, logged and skipped like any other.
    #[error("{0}")]
    Invalid(String),
}

pub type BotResult<T> = Result<T, BotError>;
