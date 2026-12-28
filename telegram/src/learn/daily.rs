use learn_graph::{DailyRunRepository, SqliteDailyRunRepository};
use time::{Date, Duration, OffsetDateTime, UtcOffset};

use super::{Clock, Learn};
use crate::error::caught;
use crate::text::kt_is_blank;
use crate::{BotError, BotResult};

const DAILY_HOUR_VARIABLE: &str = "LEARN_DAILY_HOUR";
const DEFAULT_DAILY_HOUR: u8 = 7;
const WAIT_AFTER_FAILURE: Duration = Duration::minutes(10);

pub fn daily_hour(getenv: impl Fn(&str) -> Option<String>) -> BotResult<u8> {
    let Some(value) = getenv(DAILY_HOUR_VARIABLE).filter(|it| !kt_is_blank(it)) else {
        return Ok(DEFAULT_DAILY_HOUR);
    };
    value
        .parse()
        .ok()
        .filter(|hour| value.bytes().all(|it| it.is_ascii_digit()) && *hour < 24)
        .ok_or_else(|| {
            BotError::Invalid(format!(
                "{DAILY_HOUR_VARIABLE} must be an hour from 0 to 23, not {value:?}"
            ))
        })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JobOutcome {
    Done,
    NothingYet,
}

pub type DailyJob = Box<dyn Fn(Date) -> BotResult<JobOutcome>>;

struct ScheduledJob {
    name: &'static str,
    hour: u8,
    run: DailyJob,
    waits_until: Option<OffsetDateTime>,
}

impl ScheduledJob {
    fn may_run_at(&self, now: OffsetDateTime) -> bool {
        now.hour() >= self.hour && self.waits_until.is_none_or(|it| now >= it)
    }

    fn run_unless_done(&self, runs: &dyn DailyRunRepository, today: Date) -> BotResult<()> {
        if !runs.is_done(self.name, today)? && (self.run)(today)? == JobOutcome::Done {
            runs.record_done(self.name, today)?;
        }
        Ok(())
    }
}

pub struct DailyJobs {
    runs: Box<dyn DailyRunRepository>,
    clock: Clock,
    jobs: Vec<ScheduledJob>,
}

impl DailyJobs {
    pub fn new(learn: &Learn) -> Self {
        Self {
            runs: Box::new(SqliteDailyRunRepository::new(learn.db.clone())),
            clock: learn.clock.clone(),
            jobs: Vec::new(),
        }
    }

    pub fn every_day(mut self, name: &'static str, hour: u8, job: DailyJob) -> Self {
        self.jobs.push(ScheduledJob {
            name,
            hour,
            run: job,
            waits_until: None,
        });
        self
    }

    pub fn run_due(&mut self) {
        let utc_now = || (self.clock)().to_offset(UtcOffset::UTC);
        for job in &mut self.jobs {
            let now = utc_now();
            if !job.may_run_at(now) {
                continue;
            }
            if let Err(message) = caught(|| job.run_unless_done(self.runs.as_ref(), now.date())) {
                eprintln!("Error running the daily job {}: {message}", job.name);
                job.waits_until = Some(utc_now() + WAIT_AFTER_FAILURE);
            }
        }
    }
}
