mod chat;
pub mod daily;
mod digest;
pub mod owner;
mod rank;
mod review;
pub mod settings;
pub mod view;

use std::rc::Rc;

use rusqlite::Connection;
use time::OffsetDateTime;

use crate::api::TelegramApi;
use daily::DailyJobs;
use owner::OwnerRoutes;

pub type Clock = Rc<dyn Fn() -> OffsetDateTime>;

#[derive(Clone)]
pub struct Learn {
    pub db: Rc<Connection>,
    pub telegram_api: Rc<dyn TelegramApi>,
    pub clock: Clock,
    pub owner_id: i64,
    pub daily_hour: u8,
}

pub struct Installed {
    pub routes: OwnerRoutes,
    pub jobs: DailyJobs,
}

pub fn install(learn: &Learn) -> Installed {
    let nothing = Installed {
        routes: OwnerRoutes::new(learn),
        jobs: DailyJobs::new(learn),
    };
    [digest::install, review::install, rank::install]
        .into_iter()
        .fold(nothing, |installed, install| install(learn, installed))
}
