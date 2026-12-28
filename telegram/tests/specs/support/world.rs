use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use indexmap::IndexMap;
use rusqlite::Connection;
use split_core::{
    Cents, Expense, ExpenseId, ExpenseRepository, ExpenseShare, GroupId, MemberId, Settlement, SettlementId,
    SettlementRepository, SplitType,
};
use split_storage::{
    SqliteExpenseRepository, SqliteGroupRepository, SqliteMemberRepository, SqlitePlatformDirectory,
    SqliteSettlementRepository, SqliteSplitFlowStateRepository,
};
use split_telegram::commands::{ExpensesCommand, SplitExpenseCommand};
use split_telegram::identity::{IdentityResolver, IdentityResolving};
use split_telegram::poll::PollLoop;
use split_telegram::router::{CallbackContext, CommandContext, ReplyContext};
use split_telegram::splitflow::{
    PendingSplit, PendingSplitDraft, SplitDraftReplyHandler, SplitFlowCallbackHandler, SplitFlowReplyHandler,
    SplitFlowStarter, SplitState, SplitStateStore,
};
use time::OffsetDateTime;

use super::basics::{at, test_database};
use super::fake_api::FakeTelegramApi;
use super::transcript::{newest_force_reply_prompt, render_chat, visible_buttons};

pub const CHAT_ID: i64 = -100;

// One group chat with the real handlers wired to a real database, driven the way people drive it.
pub struct World {
    pub db: Rc<Connection>,
    pub platform_directory: Rc<SqlitePlatformDirectory>,
    pub group_repository: Rc<SqliteGroupRepository>,
    pub member_repository: Rc<SqliteMemberRepository>,
    pub expense_repository: Rc<SqliteExpenseRepository>,
    pub settlement_repository: Rc<SqliteSettlementRepository>,
    pub resolver: Rc<IdentityResolver>,
    pub api: Rc<FakeTelegramApi>,
    pub split_state_store: Rc<SplitStateStore>,
    pub flow_starter: Rc<SplitFlowStarter>,
    pub split_command: Rc<SplitExpenseCommand>,
    pub expenses_command: ExpensesCommand,
    pub callback_handler: SplitFlowCallbackHandler,
    pub reply_handler: SplitFlowReplyHandler,
    pub draft_handler: SplitDraftReplyHandler,
    pub time: Rc<Cell<OffsetDateTime>>,
    pub bot: RefCell<Option<PollLoop>>,
    group_id: RefCell<Option<GroupId>>,
    names: RefCell<HashMap<MemberId, String>>,
    actors: RefCell<HashMap<String, (MemberId, String)>>,
}

impl Default for World {
    fn default() -> Self {
        World::new()
    }
}

impl World {
    pub fn new() -> Self {
        let db = test_database();
        let platform_directory = Rc::new(SqlitePlatformDirectory::new(db.clone()));
        let group_repository = Rc::new(SqliteGroupRepository::new(db.clone()));
        let member_repository = Rc::new(SqliteMemberRepository::new(db.clone()));
        let expense_repository = Rc::new(SqliteExpenseRepository::new(db.clone()));
        let settlement_repository = Rc::new(SqliteSettlementRepository::new(db.clone()));
        let resolver = Rc::new(IdentityResolver::new(
            platform_directory.clone(),
            member_repository.clone(),
            group_repository.clone(),
        ));
        let api = Rc::new(FakeTelegramApi::default());
        let split_state_store = Rc::new(SplitStateStore::new(Rc::new(SqliteSplitFlowStateRepository::new(
            db.clone(),
        ))));
        let flow_starter = Rc::new(SplitFlowStarter::new(
            split_state_store.clone(),
            member_repository.clone(),
            platform_directory.clone(),
            expense_repository.clone(),
            api.clone(),
        ));
        let split_command = Rc::new(SplitExpenseCommand::new(
            platform_directory.clone(),
            group_repository.clone(),
            member_repository.clone(),
            resolver.clone(),
            api.clone(),
            split_state_store.clone(),
            flow_starter.clone(),
        ));
        let expenses_command = ExpensesCommand::new(
            group_repository.clone(),
            member_repository.clone(),
            expense_repository.clone(),
            platform_directory.clone(),
            api.clone(),
            split_state_store.clone(),
        );
        let callback_handler = SplitFlowCallbackHandler::new(
            split_state_store.clone(),
            member_repository.clone(),
            expense_repository.clone(),
            platform_directory.clone(),
            api.clone(),
        );
        let reply_handler = SplitFlowReplyHandler::new(
            split_state_store.clone(),
            member_repository.clone(),
            platform_directory.clone(),
            api.clone(),
        );
        let draft_handler = SplitDraftReplyHandler::new(
            split_state_store.clone(),
            member_repository.clone(),
            platform_directory.clone(),
            api.clone(),
            flow_starter.clone(),
            resolver.clone(),
        );
        World {
            db,
            platform_directory,
            group_repository,
            member_repository,
            expense_repository,
            settlement_repository,
            resolver,
            api,
            split_state_store,
            flow_starter,
            split_command,
            expenses_command,
            callback_handler,
            reply_handler,
            draft_handler,
            time: Rc::new(Cell::new(at("2026-12-28T07:00:00Z"))),
            bot: RefCell::new(None),
            group_id: RefCell::new(None),
            names: RefCell::new(HashMap::new()),
            actors: RefCell::new(HashMap::new()),
        }
    }

    // The group the scenario is about, once a personas chain or alice_and_bobby_in_group resolved it.
    pub fn group_id(&self) -> GroupId {
        self.group_id
            .borrow()
            .clone()
            .expect("No group resolved yet: start with e.g. personas().alice().in_group().")
    }

    pub fn set_group_id(&self, group_id: GroupId) {
        *self.group_id.borrow_mut() = Some(group_id);
    }

    pub fn member(&self, external_id: &str, username: Option<&str>, display_name: &str) -> MemberId {
        let member_id = self
            .resolver
            .resolve_member(external_id, username, display_name)
            .unwrap();
        let name = username.unwrap_or(display_name).to_string();
        self.names.borrow_mut().insert(member_id.clone(), name.clone());
        self.actors
            .borrow_mut()
            .insert(name, (member_id.clone(), external_id.to_string()));
        member_id
    }

    pub fn group(&self, external_chat_id: &str) -> GroupId {
        self.resolver.resolve_group(external_chat_id).unwrap()
    }

    pub fn joined(&self, group_id: &GroupId, member_ids: &[MemberId]) {
        for member_id in member_ids {
            self.resolver.ensure_group_membership(group_id, member_id).unwrap();
        }
    }

    pub fn alice(&self) -> MemberId {
        self.member("1", Some("alice"), "Alice")
    }

    // A Telegram username is at least 5 characters, so the second persona is "bobby", never "bob".
    pub fn bobby(&self) -> MemberId {
        self.member("2", Some("bobby"), "Bob")
    }

    pub fn carol(&self) -> MemberId {
        self.member("3", Some("carol"), "Carol")
    }

    pub fn personas(&self) -> Personas<'_> {
        Personas {
            world: self,
            resolved: IndexMap::new(),
        }
    }

    pub fn name_of(&self, member_id: &MemberId) -> String {
        self.names
            .borrow()
            .get(member_id)
            .cloned()
            .unwrap_or_else(|| member_id.value().to_string())
    }

    pub fn id_of(&self, actor: &str) -> MemberId {
        self.actors.borrow()[actor].0.clone()
    }

    fn external_id_of(&self, actor: &str) -> String {
        self.actors.borrow()[actor].1.clone()
    }

    pub fn chat(&self) -> String {
        render_chat(&self.api.events.borrow(), None)
    }

    pub fn chat_tail(&self, tail: usize) -> String {
        render_chat(&self.api.events.borrow(), Some(tail))
    }

    // Alice talks to the bot first and is a member; Bobby is known by username but not yet a member.
    pub fn alice_and_bobby_in_group(&self) {
        let alice = self.alice();
        let group_id = self.group("-100");
        self.set_group_id(group_id.clone());
        self.joined(&group_id, &[alice]);
        self.bobby();
    }

    pub fn command_context(&self, actor: &str, args: &str) -> CommandContext {
        CommandContext {
            chat_id: CHAT_ID,
            member_id: self.id_of(actor),
            external_user_id: self.external_id_of(actor),
            group_id: self.group_id(),
            args: args.to_string(),
        }
    }

    pub fn split(&self, actor: &str, args: &str) {
        self.api.user_said(actor, &format!("/split {args}"), None);
        self.split_command.handle(&self.command_context(actor, args)).unwrap();
    }

    pub fn expenses_pending(&self, actor: &str) {
        self.api.user_said(actor, "/expenses pending", None);
        self.expenses_command
            .handle(&self.command_context(actor, "pending"))
            .unwrap();
    }

    // When two open flows show the same label the test must say which message it means.
    pub fn tap(&self, actor: &str, label: &str, on_message: Option<i64>) {
        let matches = visible_buttons(&self.api.events.borrow(), label);
        let (message_id, data) = match on_message {
            Some(id) => matches.iter().find(|it| it.0 == id).cloned().unwrap_or_else(|| {
                panic!(
                    "No button labelled \"{label}\" on message #{id}. Chat:\n{}",
                    self.chat()
                )
            }),
            None if matches.is_empty() => panic!("No button labelled \"{label}\" in the chat. Chat:\n{}", self.chat()),
            None if matches.len() > 1 => panic!(
                "\"{label}\" appears on messages {:?}; pass on_message to say which one. Chat:\n{}",
                matches.iter().map(|it| it.0).collect::<Vec<_>>(),
                self.chat()
            ),
            None => matches[0].clone(),
        };
        self.tap_data(actor, message_id, &data);
    }

    pub fn tap_data(&self, actor: &str, message_id: i64, data: &str) {
        self.api.user_tapped(actor, message_id, data);
        self.callback_handler
            .handle(&self.callback_context(&self.id_of(actor), message_id, data))
            .unwrap();
    }

    pub fn callback_context(&self, member_id: &MemberId, message_id: i64, data: &str) -> CallbackContext {
        CallbackContext {
            chat_id: CHAT_ID,
            member_id: member_id.clone(),
            group_id: self.group_id(),
            callback_query_id: "cbq1".to_string(),
            message_id,
            data: data.to_string(),
        }
    }

    pub fn reply_to_prompt(&self, actor: &str, text: &str) {
        let prompt = newest_force_reply_prompt(&self.api.events.borrow())
            .unwrap_or_else(|| panic!("There is no prompt to reply to. Chat:\n{}", self.chat()));
        self.reply_to(actor, prompt, text);
    }

    pub fn reply_to(&self, actor: &str, message_id: i64, text: &str) {
        self.api.user_said(actor, text, Some(message_id));
        self.reply_handler
            .handle(&self.reply_context(&self.id_of(actor), message_id, text))
            .unwrap();
    }

    pub fn reply_context(&self, member_id: &MemberId, message_id: i64, text: &str) -> ReplyContext {
        ReplyContext {
            chat_id: CHAT_ID,
            member_id: member_id.clone(),
            group_id: self.group_id(),
            reply_to_message_id: message_id,
            text: text.to_string(),
        }
    }

    pub fn states(&self) -> Vec<SplitState> {
        self.split_state_store.list_all(CHAT_ID).unwrap()
    }

    pub fn flows(&self) -> Vec<PendingSplit> {
        self.states()
            .into_iter()
            .filter_map(|it| match it {
                SplitState::Split(flow) => Some(flow),
                SplitState::Draft(_) => None,
            })
            .collect()
    }

    pub fn drafts(&self) -> Vec<PendingSplitDraft> {
        self.states()
            .into_iter()
            .filter_map(|it| match it {
                SplitState::Draft(draft) => Some(draft),
                SplitState::Split(_) => None,
            })
            .collect()
    }

    // The single open split in this chat, or None once it's been confirmed or cancelled.
    pub fn current_flow(&self) -> Option<PendingSplit> {
        let flows = self.flows();
        if flows.len() == 1 {
            flows.into_iter().next()
        } else {
            None
        }
    }

    pub fn current_draft(&self) -> Option<PendingSplitDraft> {
        let drafts = self.drafts();
        if drafts.len() == 1 {
            drafts.into_iter().next()
        } else {
            None
        }
    }

    pub fn flow_for(&self, description: &str) -> Option<PendingSplit> {
        let flows: Vec<_> = self
            .flows()
            .into_iter()
            .filter(|it| it.description == description)
            .collect();
        if flows.len() == 1 {
            flows.into_iter().next()
        } else {
            None
        }
    }

    pub fn set_flow(&self, flow: PendingSplit) {
        self.split_state_store.set(CHAT_ID, &SplitState::Split(flow)).unwrap();
    }

    pub fn shares_of_the_only_expense(&self) -> IndexMap<MemberId, Cents> {
        let expenses = self.expense_repository.list_active(&self.group_id()).unwrap();
        assert_eq!(expenses.len(), 1, "expected exactly one expense");
        expenses[0]
            .shares
            .iter()
            .map(|it| (it.member_id.clone(), it.share_amount))
            .collect()
    }

    pub fn expense_created_with(&self, shares: &[(&str, Cents)]) {
        let expected: IndexMap<MemberId, Cents> = shares
            .iter()
            .map(|(actor, cents)| (self.id_of(actor), *cents))
            .collect();
        assert_eq!(sorted(self.shares_of_the_only_expense()), sorted(expected));
    }

    pub fn active_expenses(&self) -> Vec<Expense> {
        self.expense_repository.list_active(&self.group_id()).unwrap()
    }

    pub fn add_expense(&self, expense: Expense) {
        self.expense_repository.create(&expense).unwrap();
    }

    pub fn add_settlement(&self, settlement: Settlement) {
        self.settlement_repository.create(&settlement).unwrap();
    }
}

pub fn sorted(map: IndexMap<MemberId, Cents>) -> Vec<(MemberId, Cents)> {
    let mut entries: Vec<_> = map.into_iter().collect();
    entries.sort();
    entries
}

// A cast built one persona at a time, ended by in_group (all become members) or known (none are).
pub struct Personas<'a> {
    world: &'a World,
    resolved: IndexMap<String, MemberId>,
}

impl Personas<'_> {
    pub fn alice(mut self) -> Self {
        self.resolved.insert("alice".into(), self.world.alice());
        self
    }

    pub fn bobby(mut self) -> Self {
        self.resolved.insert("bobby".into(), self.world.bobby());
        self
    }

    pub fn carol(mut self) -> Self {
        self.resolved.insert("carol".into(), self.world.carol());
        self
    }

    pub fn in_group(self) -> GroupOf {
        let group_id = self.world.group("-100");
        self.world
            .joined(&group_id, &self.resolved.values().cloned().collect::<Vec<_>>());
        self.world.set_group_id(group_id.clone());
        GroupOf {
            group_id,
            members: self.resolved,
        }
    }

    pub fn known(self) -> GroupOf {
        let group_id = self.world.group("-100");
        self.world.set_group_id(group_id.clone());
        GroupOf {
            group_id,
            members: self.resolved,
        }
    }
}

// Read back by name rather than by position, so reordering a chain can't swap people.
pub struct GroupOf {
    pub group_id: GroupId,
    members: IndexMap<String, MemberId>,
}

impl GroupOf {
    pub fn alice(&self) -> MemberId {
        self.members["alice"].clone()
    }

    pub fn bobby(&self) -> MemberId {
        self.members["bobby"].clone()
    }

    pub fn carol(&self) -> MemberId {
        self.members["carol"].clone()
    }
}

pub struct ExpenseBuilder(Expense);

pub fn expense(id: &str, group_id: &GroupId, payer: &MemberId, amount: Cents, created_at: &str) -> ExpenseBuilder {
    ExpenseBuilder(Expense {
        id: ExpenseId::new(id),
        group_id: group_id.clone(),
        currency: "USD".into(),
        description: "dinner".into(),
        amount,
        payer_id: payer.clone(),
        split_type: SplitType::Equal,
        created_by: payer.clone(),
        created_at: at(created_at),
        shares: vec![],
        deleted_at: None,
    })
}

impl ExpenseBuilder {
    pub fn currency(mut self, currency: &str) -> Self {
        self.0.currency = currency.into();
        self
    }

    pub fn description(mut self, description: &str) -> Self {
        self.0.description = description.into();
        self
    }

    pub fn split_type(mut self, split_type: SplitType) -> Self {
        self.0.split_type = split_type;
        self
    }

    pub fn share(mut self, member: &MemberId, cents: Cents) -> Self {
        self.0.shares.push(ExpenseShare {
            member_id: member.clone(),
            share_amount: cents,
        });
        self
    }

    pub fn build(self) -> Expense {
        self.0
    }
}

pub fn settlement(
    id: &str,
    group_id: &GroupId,
    from: &MemberId,
    to: &MemberId,
    amount: Cents,
    currency: &str,
    created_at: &str,
) -> Settlement {
    Settlement {
        id: SettlementId::new(id),
        group_id: group_id.clone(),
        currency: currency.into(),
        from_member_id: from.clone(),
        to_member_id: to.clone(),
        amount,
        created_by: from.clone(),
        created_at: at(created_at),
        deleted_at: None,
    }
}
