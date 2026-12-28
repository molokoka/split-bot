use std::rc::Rc;

use learn_core::html::{Candidate, Decision, render_candidate};
use learn_graph::{
    Concept, ConceptRepository, ConceptStatus, DigestEntry, DigestRepository, SqliteConceptRepository,
    SqliteDigestRepository,
};
use time::Date;
use time::format_description::BorrowedFormatItem;
use time::macros::format_description;

use super::Learn;
use super::daily::{DailyJob, JobOutcome};
use super::owner::{OwnerTap, OwnerTapHandler, callback_data};
use crate::BotResult;
use crate::api::{ApiError, InlineKeyboardButton, InlineKeyboardMarkup, InputRichMessage, TelegramApi};

pub const DIGEST_JOB: &str = "digest";
pub const CALLBACK_PREFIX: &str = "digest";

const DAY: &[BorrowedFormatItem<'_>] = format_description!("[year]-[month]-[day]");
const LONGEST_TEXT: usize = 1000;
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
        let day = Date::parse(parts.next()?, DAY).ok()?;
        let position = parts.next()?.parse().ok()?;
        let name = parts.next()?;
        let status = CHOICES.iter().find(|it| it.name == name)?.status;
        Some(Self { day, position, status })
    }
}

pub fn job(learn: &Learn) -> DailyJob {
    let digests = Digests::new(learn);
    Box::new(move |today| digests.send(today))
}

pub fn tap(learn: &Learn) -> OwnerTapHandler {
    let digests = Digests::new(learn);
    Box::new(move |tap| digests.tap(tap))
}

struct Digests {
    digest_repository: SqliteDigestRepository,
    concept_repository: SqliteConceptRepository,
    telegram_api: Rc<dyn TelegramApi>,
    owner_id: i64,
}

impl Digests {
    fn new(learn: &Learn) -> Self {
        Self {
            digest_repository: SqliteDigestRepository::new(learn.db.clone()),
            concept_repository: SqliteConceptRepository::new(learn.db.clone()),
            telegram_api: learn.telegram_api.clone(),
            owner_id: learn.owner_id,
        }
    }

    fn send(&self, today: Date) -> BotResult<JobOutcome> {
        let entries = self.digest_repository.list_or_pick(today)?;
        if entries.is_empty() {
            return Ok(JobOutcome::NothingYet);
        }
        for entry in entries.iter().filter(|it| !it.is_confirmed) {
            match self.telegram_api.send_rich_message(
                self.owner_id,
                &message(&entry.concept),
                Some(&keyboard(today, entry)),
            ) {
                Ok(_) => self.digest_repository.confirm(today, entry.position)?,
                Err(ApiError::Refused(refusal)) if refusal.is_about_the_message() => {
                    eprintln!("Telegram rejected the concept {}: {refusal}", entry.concept.slug);
                }
                Err(error) => return Err(error.into()),
            }
        }
        Ok(JobOutcome::Done)
    }

    fn tap(&self, tap: &OwnerTap) -> BotResult<()> {
        let Some((day, entry)) = self.decide(&tap.data)? else {
            self.telegram_api
                .answer_callback_query(&tap.callback_query_id, Some(DIGEST_GONE), true)?;
            return Ok(());
        };
        if let Err(error) = self.telegram_api.edit_rich_message(
            tap.chat_id,
            tap.message_id,
            &message(&entry.concept),
            Some(&keyboard(day, &entry)),
        ) {
            eprintln!("Error redrawing concept {} of {day}: {error}", entry.position);
        }
        self.telegram_api
            .answer_callback_query(&tap.callback_query_id, None, false)?;
        Ok(())
    }

    fn decide(&self, data: &str) -> BotResult<Option<(Date, DigestEntry)>> {
        let Some(DigestTap { day, position, status }) = DigestTap::parse(data) else {
            return Ok(None);
        };
        let Some(entry) = self.digest_repository.find(day, position)? else {
            return Ok(None);
        };
        self.concept_repository.set_status(&entry.concept.slug, status)?;
        Ok(self.digest_repository.find(day, position)?.map(|it| (day, it)))
    }
}

fn message(concept: &Concept) -> InputRichMessage {
    InputRichMessage::html(render_candidate(&candidate(concept)))
}

fn candidate(concept: &Concept) -> Candidate {
    Candidate {
        term: concept.term.clone(),
        definition: shortened(&concept.definition),
        example: shortened(&concept.example),
        decision: match concept.status {
            ConceptStatus::Candidate => None,
            ConceptStatus::Kept => Some(Decision::Kept),
            ConceptStatus::Skipped => Some(Decision::Skipped),
            ConceptStatus::Known => Some(Decision::Known),
        },
    }
}

fn shortened(text: &str) -> String {
    if text.chars().count() <= LONGEST_TEXT {
        return text.to_string();
    }
    text.chars().take(LONGEST_TEXT - 1).chain(['…']).collect()
}

fn keyboard(day: Date, entry: &DigestEntry) -> InlineKeyboardMarkup {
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
    InlineKeyboardMarkup {
        inline_keyboard: vec![CHOICES.iter().map(button).collect()],
    }
}
