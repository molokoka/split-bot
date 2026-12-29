use std::rc::Rc;

use learn_core::schedule::{self, Grade, new_cards_allowed, place_new_card};
use learn_graph::{
    Card, CardKind, CardRepository, Concept, ConceptStatus, NewCard, Review, ReviewRepository, SqliteCardRepository,
    SqliteReviewRepository,
};
use time::{Date, OffsetDateTime, UtcOffset};

use super::chat::{OwnerChat, OwnerMessage};
use super::daily::JobOutcome;
use super::owner::{OwnerTap, callback_data};
use super::view::{grade_label, render_card, render_reviewed_card};
use super::{Clock, Installed, Learn};
use crate::BotResult;
use crate::api::InlineKeyboardButton;
use crate::text::kt_is_blank;

const JOB: &str = "cards";
const CALLBACK_PREFIX: &str = "card";

const NOTHING_DUE: &str = "Nothing to review today.";
const CARD_GONE: &str = "This card no longer exists.";
const NOT_KEPT: &str = "You no longer keep this concept.";

struct CardTap {
    card: i64,
    grade: Grade,
}

impl CardTap {
    fn parse(data: &str) -> Option<Self> {
        let (card, grade) = data.split_once(':')?;
        Some(Self {
            card: card.parse().ok()?,
            grade: Grade::from_name(grade)?,
        })
    }
}

enum Graded {
    Stored(Card),
    Refused(Card),
}

pub fn install(learn: &Learn, installed: Installed) -> Installed {
    let cards = Rc::new(CardReview::new(learn));
    let (asked, tapped) = (cards.clone(), cards.clone());
    Installed {
        routes: installed
            .routes
            .on_command("review", Box::new(move |_| asked.review()))
            .on_callback(CALLBACK_PREFIX, Box::new(move |tap| tapped.grade(tap))),
        jobs: installed
            .jobs
            .every_day(JOB, learn.daily_hour, Box::new(move |today| cards.send(today))),
    }
}

struct CardReview {
    card_repository: SqliteCardRepository,
    review_repository: SqliteReviewRepository,
    chat: OwnerChat,
    clock: Clock,
}

impl CardReview {
    fn new(learn: &Learn) -> Self {
        Self {
            card_repository: SqliteCardRepository::new(learn.db.clone()),
            review_repository: SqliteReviewRepository::new(learn.db.clone()),
            chat: OwnerChat::new(learn),
            clock: learn.clock.clone(),
        }
    }

    fn utc_now(&self) -> OffsetDateTime {
        (self.clock)().to_offset(UtcOffset::UTC)
    }

    fn send(&self, today: Date) -> BotResult<JobOutcome> {
        self.make_new_cards(today)?;
        self.send_cards(&self.card_repository.due(today)?, today);
        Ok(JobOutcome::Done)
    }

    fn review(&self) -> BotResult<()> {
        let today = self.utc_now().date();
        let due = self.card_repository.due(today)?;
        if due.is_empty() {
            return self.chat.say(NOTHING_DUE);
        }
        self.send_cards(&due, today);
        Ok(())
    }

    fn make_new_cards(&self, today: Date) -> BotResult<()> {
        let free_places = new_cards_allowed(self.card_repository.created_on(today)?);
        for concept in self
            .card_repository
            .kept_without_card(CardKind::Recognition, free_places)?
        {
            self.card_repository.add(&recognition_card(&concept, today))?;
        }
        Ok(())
    }

    fn send_cards(&self, due: &[Card], today: Date) {
        let _already_logged = self.chat.send_each(due, |card| message(card, None, today), |_| Ok(()));
    }

    fn grade(&self, tap: &OwnerTap) -> BotResult<()> {
        let now = self.utc_now();
        match self.store_grade(&tap.data, now)? {
            None => self.chat.alert(tap, CARD_GONE),
            Some(Graded::Stored(card)) => {
                self.redraw(tap, &card, now.date())?;
                self.chat.answer(tap)
            }
            Some(Graded::Refused(card)) => {
                let alerted = self.chat.alert(tap, &refusal(&card));
                self.redraw(tap, &card, now.date())?;
                alerted
            }
        }
    }

    fn store_grade(&self, data: &str, now: OffsetDateTime) -> BotResult<Option<Graded>> {
        let Some(CardTap { card: id, grade }) = CardTap::parse(data) else {
            return Ok(None);
        };
        let Some(card) = self.card_repository.find(id)? else {
            return Ok(None);
        };
        let review = Review {
            card: id,
            reviewed_at: now,
            grade,
        };
        let placement = schedule::review(card.placement.step, grade, now.date());
        let is_stored = self.review_repository.record(&review, placement)?;
        let outcome = if is_stored { Graded::Stored } else { Graded::Refused };
        Ok(self.card_repository.find(id)?.map(outcome))
    }

    fn redraw(&self, tap: &OwnerTap, card: &Card, today: Date) -> BotResult<()> {
        let latest = self.review_repository.latest(card.id)?;
        self.chat.redraw(tap, &message(card, latest.as_ref(), today));
        Ok(())
    }
}

fn recognition_card(concept: &Concept, today: Date) -> NewCard {
    NewCard {
        concept: concept.slug.clone(),
        kind: CardKind::Recognition,
        front: format!("What is “{}”?", concept.term),
        back: if kt_is_blank(&concept.example) {
            concept.definition.clone()
        } else {
            format!("{}\n{}", concept.definition, concept.example)
        },
        placement: place_new_card(today),
        created_day: today,
    }
}

fn refusal(card: &Card) -> String {
    if card.concept_status == ConceptStatus::Kept {
        format!("Already reviewed. Next review {}.", card.placement.due_day)
    } else {
        NOT_KEPT.to_string()
    }
}

fn message(card: &Card, latest: Option<&Review>, today: Date) -> OwnerMessage {
    let is_open = card.concept_status == ConceptStatus::Kept && card.placement.due_day <= today;
    let html = match latest {
        Some(review) if !is_open => render_reviewed_card(card, review.grade),
        _ => render_card(card),
    };
    OwnerMessage {
        about: format!("card {} of {}", card.id, card.concept),
        html,
        buttons: if is_open { grade_buttons(card.id) } else { Vec::new() },
    }
}

fn grade_buttons(card: i64) -> Vec<InlineKeyboardButton> {
    Grade::ALL
        .iter()
        .map(|grade| {
            InlineKeyboardButton::callback(
                grade_label(*grade),
                callback_data(CALLBACK_PREFIX, &format!("{card}:{}", grade.name())),
            )
        })
        .collect()
}
