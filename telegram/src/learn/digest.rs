use std::rc::Rc;

use learn_core::day;
use learn_core::schedule::MAX_NEW_CONCEPTS_PER_DAY;
use learn_graph::{
    ConceptRepository, ConceptStatus, DigestEntry, DigestRepository, SqliteConceptRepository, SqliteDigestRepository,
};
use time::Date;

use super::chat::{OwnerChat, OwnerMessage};
use super::daily::JobOutcome;
use super::owner::{OwnerTap, callback_data};
use super::view::render_concept;
use super::{Installed, Learn};
use crate::BotResult;
use crate::api::InlineKeyboardButton;

const JOB: &str = "digest";
const CALLBACK_PREFIX: &str = "digest";
const DIGEST_GONE: &str = "This digest is no longer available.";

const CHOICES: [Choice; 3] = [
    Choice {
        name: "keep",
        label: "Keep",
        status: ConceptStatus::Kept,
    },
    Choice {
        name: "skip",
        label: "Skip",
        status: ConceptStatus::Skipped,
    },
    Choice {
        name: "know",
        label: "Know it",
        status: ConceptStatus::Known,
    },
];

struct Choice {
    name: &'static str,
    label: &'static str,
    status: ConceptStatus,
}

struct DigestTap {
    day: Date,
    position: i64,
    status: ConceptStatus,
}

impl DigestTap {
    fn parse(data: &str) -> Option<Self> {
        let mut parts = data.splitn(3, ':');
        let day = day::parse(parts.next()?).ok()?;
        let position = parts.next()?.parse().ok()?;
        let name = parts.next()?;
        let status = CHOICES.iter().find(|it| it.name == name)?.status;
        Some(Self { day, position, status })
    }
}

pub fn install(learn: &Learn, installed: Installed) -> Installed {
    let digests = Rc::new(Digests::new(learn));
    let tapped = digests.clone();
    Installed {
        routes: installed
            .routes
            .on_callback(CALLBACK_PREFIX, Box::new(move |tap| tapped.tap(tap))),
        jobs: installed
            .jobs
            .every_day(JOB, learn.daily_hour, Box::new(move |today| digests.send(today))),
    }
}

struct Digests {
    digest_repository: SqliteDigestRepository,
    concept_repository: SqliteConceptRepository,
    chat: OwnerChat,
}

impl Digests {
    fn new(learn: &Learn) -> Self {
        Self {
            digest_repository: SqliteDigestRepository::new(learn.db.clone()),
            concept_repository: SqliteConceptRepository::new(learn.db.clone()),
            chat: OwnerChat::new(learn),
        }
    }

    fn send(&self, today: Date) -> BotResult<JobOutcome> {
        let mut entries = self.digest_repository.list_or_pick(today, MAX_NEW_CONCEPTS_PER_DAY)?;
        if entries.is_empty() {
            return Ok(JobOutcome::NothingYet);
        }
        entries.retain(|it| !it.is_confirmed);
        self.chat.send_each(
            &entries,
            |entry| message(today, entry),
            |entry| Ok(self.digest_repository.confirm(today, entry.position)?),
        )?;
        Ok(JobOutcome::Done)
    }

    fn tap(&self, tap: &OwnerTap) -> BotResult<()> {
        let Some((day, entry)) = self.decide(&tap.data)? else {
            return self.chat.alert(tap, DIGEST_GONE);
        };
        self.chat.redraw(tap, &message(day, &entry));
        self.chat.answer(tap)
    }

    fn decide(&self, data: &str) -> BotResult<Option<(Date, DigestEntry)>> {
        let Some(DigestTap { day, position, status }) = DigestTap::parse(data) else {
            return Ok(None);
        };
        let Some(mut entry) = self.digest_repository.find(day, position)? else {
            return Ok(None);
        };
        self.concept_repository.set_status(&entry.concept.slug, status)?;
        entry.concept.status = status;
        Ok(Some((day, entry)))
    }
}

fn message(day: Date, entry: &DigestEntry) -> OwnerMessage {
    let button = |choice: &Choice| {
        let mark = if choice.status == entry.concept.status {
            "✓ "
        } else {
            ""
        };
        InlineKeyboardButton::callback(
            format!("{mark}{}", choice.label),
            callback_data(CALLBACK_PREFIX, &format!("{day}:{}:{}", entry.position, choice.name)),
        )
    };
    OwnerMessage {
        about: format!("the concept {}", entry.concept.slug),
        html: render_concept(&entry.concept),
        buttons: CHOICES.iter().map(button).collect(),
    }
}
