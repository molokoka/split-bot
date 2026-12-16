use std::rc::Rc;

use rusqlite::Connection;
use split_storage::connect_database;

pub fn test_database() -> Rc<Connection> {
    connect_database(":memory:").unwrap()
}

pub fn at(text: &str) -> time::OffsetDateTime {
    split_core::parse_instant(text).unwrap()
}
