pub mod daily;
pub mod digest;
pub mod owner;
pub mod rank;
pub mod review;

use std::rc::Rc;

use rusqlite::Connection;
use time::OffsetDateTime;

use crate::api::TelegramApi;

pub type Clock = Rc<dyn Fn() -> OffsetDateTime>;

#[derive(Clone)]
pub struct Learn {
    pub db: Rc<Connection>,
    pub telegram_api: Rc<dyn TelegramApi>,
    pub clock: Clock,
    pub owner_id: i64,
}
