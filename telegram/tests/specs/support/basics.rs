use std::rc::Rc;

use rusqlite::Connection;
use split_storage::connect_database;
use split_telegram::api::{InputRichMessage, RichBlock};

pub fn test_database() -> Rc<Connection> {
    connect_database(":memory:").unwrap()
}

pub fn at(text: &str) -> time::OffsetDateTime {
    split_core::parse_instant(text).unwrap()
}

pub fn blocks_of(message: &InputRichMessage) -> &[RichBlock] {
    match message {
        InputRichMessage::Blocks(blocks) => blocks,
        InputRichMessage::Html(html) => panic!("expected blocks, got html {html:?}"),
    }
}
