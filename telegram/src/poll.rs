use std::rc::Rc;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::api::TelegramApi;
use crate::error::caught;
use crate::http_api::DEFAULT_TELEGRAM_API_BASE_URL;
use crate::learn::daily::DailyJobs;
use crate::router::CommandRouter;
use crate::text::kt_is_blank;

pub fn telegram_api_base_url(getenv: impl Fn(&str) -> Option<String>) -> String {
    getenv("TELEGRAM_API_BASE_URL")
        .filter(|it| !kt_is_blank(it))
        .map(|it| it.trim_end_matches('/').to_string())
        .unwrap_or_else(|| DEFAULT_TELEGRAM_API_BASE_URL.to_string())
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    Polling,
    Handling,
    Stopping,
}

#[derive(Clone)]
pub struct Shutdown(Arc<Mutex<Phase>>);

impl Default for Shutdown {
    fn default() -> Self {
        Self::new()
    }
}

impl Shutdown {
    pub fn new() -> Self {
        Self(Arc::new(Mutex::new(Phase::Polling)))
    }

    // Returns true when no update is in flight: every handled update is already confirmed, so exiting now loses nothing.
    pub fn request(&self) -> bool {
        let mut phase = self.phase();
        let idle = *phase == Phase::Polling;
        *phase = Phase::Stopping;
        idle
    }

    fn phase(&self) -> MutexGuard<'_, Phase> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn enter(&self, next: Phase) -> bool {
        let mut phase = self.phase();
        if *phase == Phase::Stopping {
            return false;
        }
        *phase = next;
        true
    }

    fn is_stopping(&self) -> bool {
        *self.phase() == Phase::Stopping
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum PollOutcome {
    Continue,
    Stopped,
}

// One update at a time: a failing update is logged and skipped, and the offset still moves past it.
pub struct PollLoop {
    telegram_api: Rc<dyn TelegramApi>,
    router: CommandRouter,
    offset: Option<i64>,
    shutdown: Shutdown,
    daily_jobs: Option<DailyJobs>,
}

impl PollLoop {
    pub fn new(telegram_api: Rc<dyn TelegramApi>, router: CommandRouter) -> Self {
        Self {
            telegram_api,
            router,
            offset: None,
            shutdown: Shutdown::new(),
            daily_jobs: None,
        }
    }

    pub fn with_shutdown(mut self, shutdown: Shutdown) -> Self {
        self.shutdown = shutdown;
        self
    }

    pub fn with_daily_jobs(mut self, jobs: DailyJobs) -> Self {
        self.daily_jobs = Some(jobs);
        self
    }

    pub fn offset(&self) -> Option<i64> {
        self.offset
    }

    pub fn poll_once(&mut self, timeout_seconds: u32) -> PollOutcome {
        if !self.shutdown.enter(Phase::Polling) {
            return self.stop();
        }
        let updates = match self.telegram_api.get_updates(self.offset, timeout_seconds) {
            Ok(updates) => updates,
            Err(error) => {
                eprintln!("Error fetching updates: {error}");
                Vec::new()
            }
        };
        if !self.shutdown.enter(Phase::Handling) {
            return self.stop();
        }
        for update in updates {
            if let Err(message) = caught(|| self.router.handle_update(&update)) {
                eprintln!("Error handling update {}: {message}", update.update_id);
            }
            self.offset = Some(update.update_id + 1);
            if self.shutdown.is_stopping() {
                return self.stop();
            }
        }
        if let Some(jobs) = &mut self.daily_jobs {
            jobs.run_due();
        }
        PollOutcome::Continue
    }

    // Telegram only forgets an update once a later getUpdates passes its offset, so confirm before exiting.
    fn stop(&self) -> PollOutcome {
        if self.offset.is_some()
            && let Err(error) = self.telegram_api.get_updates(self.offset, 0)
        {
            eprintln!("Error confirming handled updates: {error}");
        }
        PollOutcome::Stopped
    }
}
