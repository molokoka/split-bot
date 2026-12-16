use std::rc::Rc;
use std::time::Duration;

use rusqlite::Connection;

use crate::migrations::{MIGRATIONS, migrate};

#[derive(Debug, thiserror::Error)]
pub enum StorageError {
    #[error(transparent)]
    Sqlite(#[from] rusqlite::Error),
    #[error("{0}")]
    Migration(String),
}

pub fn connect_database(path: &str) -> Result<Rc<Connection>, StorageError> {
    let db = Connection::open(path)?;
    db.query_row("PRAGMA journal_mode=WAL", [], |_| Ok(()))?;
    db.execute_batch("PRAGMA synchronous=NORMAL; PRAGMA foreign_keys=ON;")?;
    db.busy_timeout(Duration::from_millis(5000))?;
    migrate(&db, &MIGRATIONS)?;
    Ok(Rc::new(db))
}

pub fn connect_database_from_env() -> Result<Rc<Connection>, StorageError> {
    connect_database(&std::env::var("SPLIT_DB_PATH").unwrap_or_else(|_| "./split-dev.db".to_string()))
}
