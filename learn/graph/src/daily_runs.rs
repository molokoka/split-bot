use std::rc::Rc;

use rusqlite::Connection;
use time::Date;

use crate::GraphResult;
use crate::columns::day_to_string;

pub trait DailyRunRepository {
    fn is_done(&self, job: &str, day: Date) -> GraphResult<bool>;
    fn record_done(&self, job: &str, day: Date) -> GraphResult<()>;
}

pub struct SqliteDailyRunRepository {
    db: Rc<Connection>,
}

impl SqliteDailyRunRepository {
    pub fn new(db: Rc<Connection>) -> Self {
        Self { db }
    }
}

impl DailyRunRepository for SqliteDailyRunRepository {
    fn is_done(&self, job: &str, day: Date) -> GraphResult<bool> {
        Ok(self.db.query_row(
            "SELECT EXISTS (SELECT 1 FROM daily_run WHERE job = ? AND day = ?)",
            [job, &day_to_string(day)],
            |row| row.get(0),
        )?)
    }

    fn record_done(&self, job: &str, day: Date) -> GraphResult<()> {
        self.db.execute(
            "INSERT INTO daily_run (job, day) VALUES (?, ?) ON CONFLICT DO NOTHING",
            [job, &day_to_string(day)],
        )?;
        Ok(())
    }
}
