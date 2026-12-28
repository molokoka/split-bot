use std::rc::Rc;

use learn_core::html::{self, render_card, render_reviewed_card};
use learn_core::schedule::{self, Grade, new_cards_allowed, place_new_card};
use learn_graph::{
    Card, CardKind, CardRepository, Concept, ConceptStatus, NewCard, Review, ReviewRepository, SqliteCardRepository,
    SqliteReviewRepository,
};
use time::{Date, OffsetDateTime, UtcOffset};

use super::daily::{DailyJob, JobOutcome};
use super::owner::{OwnerCommand, OwnerCommandHandler, OwnerTap, OwnerTapHandler, callback_data};
use super::{Clock, Learn, shortened};
use crate::BotResult;
use crate::api::{ApiError, InlineKeyboardButton, InlineKeyboardMarkup, InputRichMessage, TelegramApi};
use crate::text::kt_is_blank;

pub const CARDS_JOB: &str = "cards";
pub const CALLBACK_PREFIX: &str = "card";

const NOTHING_DUE: &str = "Nothing to review today.";
const CARD_GONE: &str = "This card no longer exists.";
const NOT_KEPT: &str = "You no longer keep this concept.";

const GRADES: [(Grade, &str); 3] = [(Grade::Again, "Again"), (Grade::Good, "Good"), (Grade::Easy, "Easy")];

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

pub fn job(learn: &Learn) -> DailyJob {
    let cards = CardReview::new(learn);
    Box::new(move |today| cards.send(today))
}

pub fn command(learn: &Learn) -> OwnerCommandHandler {
    let cards = CardReview::new(learn);
    Box::new(move |command| cards.review(command))
}

pub fn tap(learn: &Learn) -> OwnerTapHandler {
    let cards = CardReview::new(learn);
    Box::new(move |tap| cards.grade(tap))
}

struct CardReview {
    card_repository: SqliteCardRepository,
    review_repository: SqliteReviewRepository,
    telegram_api: Rc<dyn TelegramApi>,
    clock: Clock,
    owner_id: i64,
}

impl CardReview {
    fn new(learn: &Learn) -> Self {
        Self {
            card_repository: SqliteCardRepository::new(learn.db.clone()),
            review_repository: SqliteReviewRepository::new(learn.db.clone()),
            telegram_api: learn.telegram_api.clone(),
            clock: learn.clock.clone(),
            owner_id: learn.owner_id,
        }
    }

    fn utc_now(&self) -> OffsetDateTime {
        (self.clock)().to_offset(UtcOffset::UTC)
    }

    fn send(&self, today: Date) -> BotResult<JobOutcome> {
        self.make_new_cards(today)?;
        let due = self.card_repository.due(today)?;
        self.send_cards(self.owner_id, &due, today);
        Ok(JobOutcome::Done)
    }

    fn review(&self, command: &OwnerCommand) -> BotResult<()> {
        let today = self.utc_now().date();
        let due = self.card_repository.due(today)?;
        if due.is_empty() {
            self.telegram_api.send_message(command.chat_id, NOTHING_DUE, None)?;
        }
        self.send_cards(command.chat_id, &due, today);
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

    fn send_cards(&self, chat_id: i64, due: &[Card], today: Date) {
        for card in due {
            let (message, keyboard) = drawn(card, None, today);
            match self
                .telegram_api
                .send_rich_message(chat_id, &message, keyboard.as_ref())
            {
                Ok(_) => {}
                Err(ApiError::Refused(refusal)) if refusal.is_about_the_message() => {
                    eprintln!("Telegram rejected card {} of {}: {refusal}", card.id, card.concept);
                }
                Err(error) => {
                    eprintln!(
                        "Error sending card {} of {}, sending no more: {error}",
                        card.id, card.concept
                    );
                    return;
                }
            }
        }
    }

    fn grade(&self, tap: &OwnerTap) -> BotResult<()> {
        let now = self.utc_now();
        match self.store_grade(&tap.data, now)? {
            None => self.answer(tap, Some(CARD_GONE)),
            Some(Graded::Stored(card)) => {
                self.redraw(tap, &card, now.date())?;
                self.answer(tap, None)
            }
            Some(Graded::Refused(card)) => {
                let answered = self.answer(tap, Some(&refusal(&card)));
                self.redraw(tap, &card, now.date())?;
                answered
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
        let (message, keyboard) = drawn(card, latest.as_ref(), today);
        if let Err(error) =
            self.telegram_api
                .edit_rich_message(tap.chat_id, tap.message_id, &message, keyboard.as_ref())
        {
            eprintln!("Error redrawing card {} of {}: {error}", card.id, card.concept);
        }
        Ok(())
    }

    fn answer(&self, tap: &OwnerTap, alert: Option<&str>) -> BotResult<()> {
        self.telegram_api
            .answer_callback_query(&tap.callback_query_id, alert, alert.is_some())?;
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

fn drawn(card: &Card, latest: Option<&Review>, today: Date) -> (InputRichMessage, Option<InlineKeyboardMarkup>) {
    let text = html::Card {
        front: card.front.clone(),
        back: shortened_answer(&card.back),
    };
    let next_day = card.placement.due_day;
    if card.concept_status == ConceptStatus::Kept && next_day <= today {
        return (InputRichMessage::html(render_card(&text)), Some(keyboard(card.id)));
    }
    let shown = match latest {
        Some(review) => render_reviewed_card(&text, review.grade, next_day),
        None => render_card(&text),
    };
    (InputRichMessage::html(shown), None)
}

fn shortened_answer(back: &str) -> String {
    match back.split_once('\n') {
        Some((definition, example)) => format!("{}\n{}", shortened(definition), shortened(example)),
        None => shortened(back),
    }
}

fn keyboard(card: i64) -> InlineKeyboardMarkup {
    let button = |(grade, label): (Grade, &str)| {
        InlineKeyboardButton::callback(
            label,
            callback_data(CALLBACK_PREFIX, &format!("{card}:{}", grade.name())),
        )
    };
    InlineKeyboardMarkup {
        inline_keyboard: vec![GRADES.map(button).to_vec()],
    }
}
