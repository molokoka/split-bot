use std::panic::{AssertUnwindSafe, catch_unwind};

use learn_graph::GraphError;
use split_core::RepositoryError;

use crate::api::ApiError;

#[derive(Debug, thiserror::Error)]
pub enum BotError {
    #[error(transparent)]
    Repository(#[from] RepositoryError),
    #[error(transparent)]
    Api(#[from] ApiError),
    #[error(transparent)]
    Graph(#[from] GraphError),
    // Kotlin's error()/require() failures: a broken invariant, logged and skipped like any other.
    #[error("{0}")]
    Invalid(String),
}

pub type BotResult<T> = Result<T, BotError>;

pub(crate) fn caught<T>(action: impl FnOnce() -> BotResult<T>) -> Result<T, String> {
    match catch_unwind(AssertUnwindSafe(action)) {
        Ok(result) => result.map_err(|it| it.to_string()),
        Err(payload) => Err(panic_message(payload.as_ref())),
    }
}

fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    payload
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| payload.downcast_ref::<&str>().map(|it| it.to_string()))
        .unwrap_or_else(|| "panic".to_string())
}
