use std::collections::HashMap;
use std::rc::Rc;

use learn_core::contracts::{DistilledConcept, DistilledDay, Mention};
use learn_graph::{ConceptRepository, ConceptStatus, SqliteConceptRepository, import_day};
use rusqlite::types::Value;
use split_telegram::api::{Refusal, TgCallbackQuery, TgChat, TgMessage, TgUpdate, TgUser};
use split_telegram::commands::{DmFallbackCommand, DmStartCommand, HelpCommand};
use split_telegram::learn::{self, Learn};
use split_telegram::poll::PollLoop;
use split_telegram::router::{CallbackRouting, CommandHandler, CommandRouter, DmCommandHandler, DmRouting};
use split_telegram::splitflow::SplitFlowCallbackHandler;

use super::basics::at;
use super::readable::{message_showing, readable_html};
use super::transcript::{render_chat_as, visible_buttons};
use super::world::{CHAT_ID, World};

pub const OWNER_ID: i64 = 1;
pub const DAILY_HOUR: u8 = 7;

pub const DECISIONS: [(&str, ConceptStatus, &str); 3] = [
    ("Keep", ConceptStatus::Kept, " — kept"),
    ("Skip", ConceptStatus::Skipped, " — skipped"),
    ("Know it", ConceptStatus::Known, " — known"),
];

pub fn concept_message(message_id: i64, slug: &str, status: ConceptStatus) -> String {
    let decision = DECISIONS.iter().find(|it| it.1 == status).map_or("", |it| it.2);
    let buttons = DECISIONS.map(|(label, it, _)| {
        let mark = if it == status { "✓ " } else { "" };
        format!("[{mark}{label}]")
    });
    [
        format!("#{message_id} bot:"),
        format!("     <h3>{}{decision}</h3>", slug.replace('-', " ")),
        format!("     <p>What {slug} means.</p>"),
        format!("     <p><i>Where {slug} shows up.</i></p>"),
        format!("     {}", buttons.join(" ")),
    ]
    .join("\n")
}

pub fn private_chat(user_id: i64) -> TgChat {
    TgChat {
        id: user_id,
        chat_type: "private".into(),
    }
}

pub fn group_chat() -> TgChat {
    TgChat {
        id: CHAT_ID,
        chat_type: "group".into(),
    }
}

pub fn refusal(code: impl Into<Option<i64>>, reason: &str) -> Refusal {
    Refusal {
        code: code.into(),
        reason: Some(reason.into()),
    }
}

fn user(actor: &str) -> TgUser {
    TgUser {
        id: match actor {
            "alice" => OWNER_ID,
            "bobby" => 2,
            other => panic!("no Telegram account for {other}"),
        },
        first_name: actor.into(),
        username: Some(actor.into()),
    }
}

fn update() -> TgUpdate {
    TgUpdate {
        update_id: 1,
        message: None,
        callback_query: None,
        my_chat_member: None,
    }
}

impl World {
    pub fn learn(&self) -> Learn {
        let time = self.time.clone();
        Learn {
            db: self.db.clone(),
            telegram_api: self.api.clone(),
            clock: Rc::new(move || time.get()),
            owner_id: OWNER_ID,
            daily_hour: DAILY_HOUR,
        }
    }

    pub fn set_time(&self, instant: &str) {
        self.time.set(at(instant));
    }

    pub fn split_router(&self) -> CommandRouter {
        let help = HelpCommand::new(self.api.clone());
        let start = DmStartCommand::new("split_bot", self.api.clone());
        let fallback = DmFallbackCommand::new("split_bot", self.api.clone());
        let flow = SplitFlowCallbackHandler::new(
            self.split_state_store.clone(),
            self.member_repository.clone(),
            self.expense_repository.clone(),
            self.platform_directory.clone(),
            self.api.clone(),
        );
        let commands: HashMap<String, CommandHandler> = HashMap::from([(
            "help".to_string(),
            Box::new(move |context: &_| help.handle(context)) as CommandHandler,
        )]);
        let private_commands: HashMap<String, DmCommandHandler> = HashMap::from([(
            "start".to_string(),
            Box::new(move |context: &_| start.handle(context)) as DmCommandHandler,
        )]);
        CommandRouter::new(self.resolver.clone(), commands)
            .with_callbacks(CallbackRouting {
                flow_handler: Some(Box::new(move |context| flow.handle(context))),
                static_handlers: HashMap::new(),
            })
            .with_dm(DmRouting {
                handlers: private_commands,
                fallback_handler: Some(Box::new(move |context| fallback.handle(context))),
            })
    }

    pub fn start_bot(&self) {
        let learn = learn::install(&self.learn());
        let router = self.split_router().with_owner_routes(learn.routes);
        self.run_bot(PollLoop::new(self.api.clone(), router).with_daily_jobs(learn.jobs));
    }

    pub fn run_bot(&self, bot: PollLoop) {
        *self.bot.borrow_mut() = Some(bot);
    }

    pub fn poll(&self) {
        self.poll_with(vec![]);
    }

    pub fn poll_at(&self, instant: &str) {
        self.set_time(instant);
        self.poll();
    }

    pub fn poll_with(&self, updates: Vec<TgUpdate>) {
        if self.bot.borrow().is_none() {
            self.start_bot();
        }
        *self.api.updates_to_return.borrow_mut() = updates;
        self.bot.borrow_mut().as_mut().unwrap().poll_once(30);
        self.api.updates_to_return.borrow_mut().clear();
    }

    pub fn says_in(&self, chat: TgChat, actor: &str, text: &str) {
        self.api.user_said(actor, text, None);
        self.poll_with(vec![TgUpdate {
            message: Some(TgMessage {
                message_id: 900,
                from: Some(user(actor)),
                chat,
                text: Some(text.into()),
                reply_to_message: None,
            }),
            ..update()
        }]);
    }

    pub fn taps_in(&self, chat: TgChat, actor: &str, message_id: i64, data: &str) {
        self.api.user_tapped(actor, message_id, data);
        self.poll_with(vec![TgUpdate {
            callback_query: Some(TgCallbackQuery {
                id: "cbq1".into(),
                from: user(actor),
                message: Some(TgMessage {
                    message_id,
                    from: None,
                    chat,
                    text: None,
                    reply_to_message: None,
                }),
                data: Some(data.into()),
            }),
            ..update()
        }]);
    }

    pub fn owner_says(&self, text: &str) {
        self.says_in(private_chat(OWNER_ID), "alice", text);
    }

    pub fn owner_taps_data(&self, message_id: i64, data: &str) {
        self.taps_in(private_chat(OWNER_ID), "alice", message_id, data);
    }

    pub fn owner_taps(&self, message_id: i64, label: &str) {
        let data = visible_buttons(&self.api.events.borrow(), label)
            .into_iter()
            .find(|it| it.0 == message_id)
            .unwrap_or_else(|| panic!("No button \"{label}\" on message #{message_id}. Chat:\n{}", self.chat()))
            .1;
        self.owner_taps_data(message_id, &data);
    }

    pub fn owner_taps_on(&self, shown: &str, label: &str) {
        let message_id = message_showing(&self.api.events.borrow(), shown, label)
            .unwrap_or_else(|problem| panic!("{problem} Chat:\n{}", self.readable_chat()));
        self.owner_taps(message_id, label);
    }

    pub fn readable_chat(&self) -> String {
        render_chat_as(&self.api.events.borrow(), None, readable_html)
    }

    pub fn days_recorded(&self, job: &str) -> Vec<String> {
        let mut statement = self
            .db
            .prepare("SELECT day FROM daily_run WHERE job = ? ORDER BY day")
            .unwrap();
        let days = statement.query_map([job], |r| r.get(0)).unwrap();
        days.collect::<Result<_, _>>().unwrap()
    }

    pub fn import(&self, concepts: &[(&str, u32)]) {
        let day = self.time.get().date();
        import_day(
            &self.db,
            &DistilledDay {
                day,
                concepts: concepts
                    .iter()
                    .map(|(slug, _)| DistilledConcept {
                        slug: slug.to_string(),
                        term: slug.replace('-', " "),
                        definition: format!("What {slug} means."),
                        example: format!("Where {slug} shows up."),
                        difficulty: 1,
                        sightings: vec![],
                        edges: vec![],
                    })
                    .collect(),
                mentions: concepts
                    .iter()
                    .map(|(slug, usage)| Mention {
                        slug: slug.to_string(),
                        session_id: "s1".into(),
                        project: "/split".into(),
                        count: *usage,
                    })
                    .collect(),
            },
        )
        .unwrap();
    }

    pub fn import_many(&self, count: usize) {
        let slugs: Vec<String> = (1..=count).map(|it| format!("concept-{it:02}")).collect();
        let concepts: Vec<(&str, u32)> = slugs.iter().map(|it| (it.as_str(), 1)).collect();
        self.import(&concepts);
    }

    pub fn concepts_in_chat(&self) -> Vec<String> {
        self.chat()
            .split("<h3>")
            .skip(1)
            .map(|it| it.split("</h3>").next().unwrap().to_string())
            .collect()
    }

    pub fn status_of(&self, slug: &str) -> ConceptStatus {
        SqliteConceptRepository::new(self.db.clone())
            .find(slug)
            .unwrap()
            .unwrap_or_else(|| panic!("no concept {slug}"))
            .status
    }

    pub fn decide(&self, slug: &str, status: ConceptStatus) {
        SqliteConceptRepository::new(self.db.clone())
            .set_status(slug, status)
            .unwrap();
    }

    pub fn vocabulary(&self) -> Vec<Vec<Value>> {
        [
            "concept",
            "edge",
            "sighting",
            "card",
            "review",
            "digest_entry",
            "daily_run",
        ]
        .into_iter()
        .flat_map(|table| {
            let mut statement = self.db.prepare(&format!("SELECT * FROM {table}")).unwrap();
            let columns = statement.column_count();
            statement
                .query_map([], |r| (0..columns).map(|i| r.get(i)).collect())
                .unwrap()
                .collect::<Result<Vec<Vec<Value>>, _>>()
                .unwrap()
        })
        .collect()
    }
}
