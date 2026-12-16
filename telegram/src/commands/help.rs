use std::rc::Rc;

use split_core::{GroupRepository, MemberRepository, PlatformDirectory};

use super::{BalanceCommand, SettleCommand, SplitExpenseCommand, members_and_usernames, require_group};
use crate::BotResult;
use crate::api::{BotCommand, InlineKeyboardButton, InlineKeyboardMarkup, TelegramApi};
use crate::formatting::{member_roster, mention_name};
use crate::router::{CallbackContext, CommandContext, GroupJoinContext};

// Placeholders sit in <code> because parse_mode HTML reads a bare <amount> as a tag and a bare @mention pings.
pub const HELP_TEXT: &str = "🎯 Essential
/split — log an expense you paid. A few ways to use it:
<code>/split 90 dinner @alice @bob</code> — pick Equal or Exact after
<code>/split equal 90 dinner @alice @bob</code> — split equally, no tap needed
<code>/split exact 90 dinner @alice 50 @bob 40</code> — exact amounts, right in the command
<code>/split exact 90 dinner @alice @bob</code> — exact split, enter amounts by replying
<code>/split</code> or <code>/split dinner</code> — leave anything out and I'll ask for it
(currency defaults to the group's if omitted)
/balance — see who owes you and who you owe
/members — list who I recognize in this group
/help — this message

⚙️ Advanced
/balances — see every member's balance
/expenses — last 10 expenses
/expenses pending — splits still waiting on someone's amount
/delete <code>id</code> — remove an expense (payer or admin only)
/settle <code>@person</code> <code>amount</code> — record that you paid them
/settle_suggest — minimal set of payments to settle the group up
/settlements — last 10 recorded settlements
/history — each member's balance after the last 20 splits and settlements
/currency <code>currency</code> — set this group's default currency

To mention someone in <code>/split</code> or <code>/settle</code>, they need to have sent me /start at least once.";

pub const COMMANDS_TEXT_BASIC: &str = "🎯 Essential
/split — log an expense (tap 🧾 Split below, or just run /split and I'll walk you through it)
/balance — see who owes you and who you owe
/settle <code>@person</code> <code>amount</code> — record that you paid them (or tap 🤝 Settle below)
/members — list who I recognize in this group
/commands — this message

To mention someone in <code>/split</code> or <code>/settle</code>, they need to have sent me /start at least once.";

pub const COMMANDS_TEXT_ADVANCED: &str = "⚙️ Advanced
One-line /split — skip the guided prompts and enter everything at once:
<code>/split 90 dinner @alice @bob</code> — pick Equal or Exact after
<code>/split equal 90 dinner @alice @bob</code> — split equally, no tap needed
<code>/split exact 90 dinner @alice 50 @bob 40</code> — exact amounts, right in the command
<code>/split exact 90 dinner @alice @bob</code> — exact split, enter amounts by replying
(currency defaults to the group's if omitted)

/balances — see every member's balance
/expenses — last 10 expenses
/expenses pending — splits still waiting on someone's amount
/delete <code>id</code> — remove an expense (payer or admin only)
/settle_suggest — minimal set of payments to settle the group up
/settlements — last 10 recorded settlements
/history — each member's balance after the last 20 splits and settlements
/currency <code>currency</code> — set this group's default currency";

pub const COMMANDS_CALLBACK_DATA: &str = "commands";
pub const COMMANDS_ADVANCED_CALLBACK_DATA: &str = "commands_advanced";
pub const COMMANDS_SPLIT_CALLBACK_DATA: &str = "commands_split";
pub const COMMANDS_BALANCE_CALLBACK_DATA: &str = "commands_balance";
pub const COMMANDS_SETTLE_CALLBACK_DATA: &str = "commands_settle";

pub fn bot_commands() -> Vec<BotCommand> {
    [
        ("start", "Start using the bot in this group"),
        ("commands", "Show commands"),
        ("split", "Log an expense and split it"),
        ("balance", "See who owes you and who you owe"),
        ("members", "List who I recognize in this group"),
        ("balances", "See every member's balance"),
        ("settle", "Record a payment you made"),
        ("settle_suggest", "Minimal payments to settle the group up"),
        ("settlements", "Last 10 recorded settlements"),
        ("expenses", "Last 10 expenses"),
        ("delete", "Remove an expense"),
        ("history", "Balance history after recent activity"),
        ("currency", "Set this group's default currency"),
        ("help", "Show every command in one message"),
    ]
    .into_iter()
    .map(|(command, description)| BotCommand::new(command, description))
    .collect()
}

fn commands_entry_keyboard() -> InlineKeyboardMarkup {
    InlineKeyboardMarkup {
        inline_keyboard: vec![vec![InlineKeyboardButton::callback(
            "📋 Commands",
            COMMANDS_CALLBACK_DATA,
        )]],
    }
}

fn commands_button_keyboard() -> InlineKeyboardMarkup {
    InlineKeyboardMarkup {
        inline_keyboard: vec![
            vec![
                InlineKeyboardButton::callback("🧾 Split", COMMANDS_SPLIT_CALLBACK_DATA),
                InlineKeyboardButton::callback("💰 Balance", COMMANDS_BALANCE_CALLBACK_DATA),
                InlineKeyboardButton::callback("🤝 Settle", COMMANDS_SETTLE_CALLBACK_DATA),
            ],
            vec![InlineKeyboardButton::callback(
                "⚙️ Advanced",
                COMMANDS_ADVANCED_CALLBACK_DATA,
            )],
        ],
    }
}

// A tap carries no external user id; none of the commands it stands in for read one.
fn as_command_context(context: &CallbackContext) -> CommandContext {
    CommandContext {
        chat_id: context.chat_id,
        member_id: context.member_id.clone(),
        external_user_id: String::new(),
        group_id: context.group_id.clone(),
        args: String::new(),
    }
}

pub struct HelpCommand {
    telegram_api: Rc<dyn TelegramApi>,
}

impl HelpCommand {
    pub fn new(telegram_api: Rc<dyn TelegramApi>) -> Self {
        Self { telegram_api }
    }

    pub fn handle(&self, context: &CommandContext) -> BotResult<()> {
        self.telegram_api.send_message(context.chat_id, HELP_TEXT, None)?;
        Ok(())
    }
}

pub struct CommandsCommand {
    telegram_api: Rc<dyn TelegramApi>,
    balance_command: Rc<BalanceCommand>,
    settle_command: Rc<SettleCommand>,
    split_expense_command: Rc<SplitExpenseCommand>,
}

impl CommandsCommand {
    pub fn new(
        telegram_api: Rc<dyn TelegramApi>,
        balance_command: Rc<BalanceCommand>,
        settle_command: Rc<SettleCommand>,
        split_expense_command: Rc<SplitExpenseCommand>,
    ) -> Self {
        Self {
            telegram_api,
            balance_command,
            settle_command,
            split_expense_command,
        }
    }

    pub fn handle(&self, context: &CommandContext) -> BotResult<()> {
        self.telegram_api
            .send_message(context.chat_id, COMMANDS_TEXT_BASIC, Some(&commands_button_keyboard()))?;
        Ok(())
    }

    pub fn handle_welcome_callback(&self, context: &CallbackContext) -> BotResult<()> {
        self.telegram_api
            .send_message(context.chat_id, COMMANDS_TEXT_BASIC, Some(&commands_button_keyboard()))?;
        self.answer(context)
    }

    pub fn handle_advanced_callback(&self, context: &CallbackContext) -> BotResult<()> {
        self.telegram_api
            .send_message(context.chat_id, COMMANDS_TEXT_ADVANCED, None)?;
        self.answer(context)
    }

    pub fn handle_split_callback(&self, context: &CallbackContext) -> BotResult<()> {
        self.split_expense_command.handle(&as_command_context(context))?;
        self.answer(context)
    }

    pub fn handle_balance_callback(&self, context: &CallbackContext) -> BotResult<()> {
        self.balance_command.handle(&as_command_context(context))?;
        self.answer(context)
    }

    pub fn handle_settle_callback(&self, context: &CallbackContext) -> BotResult<()> {
        self.settle_command.handle(&as_command_context(context))?;
        self.answer(context)
    }

    fn answer(&self, context: &CallbackContext) -> BotResult<()> {
        self.telegram_api
            .answer_callback_query(&context.callback_query_id, None, false)?;
        Ok(())
    }
}

fn group_welcome_text(default_currency: &str) -> String {
    format!(
        "👋 Hi! I split expenses for this group.\n\nOne thing first: everyone who'll be <code>@mentioned</code> in /split needs to send me /start — type /start here to register yourself.\n\nThis group's default currency is {default_currency} — change it anytime with /currency.\n\nTap below to see everything I can do."
    )
}

pub struct StartCommand {
    group_repository: Rc<dyn GroupRepository>,
    member_repository: Rc<dyn MemberRepository>,
    platform_directory: Rc<dyn PlatformDirectory>,
    telegram_api: Rc<dyn TelegramApi>,
}

impl StartCommand {
    pub fn new(
        group_repository: Rc<dyn GroupRepository>,
        member_repository: Rc<dyn MemberRepository>,
        platform_directory: Rc<dyn PlatformDirectory>,
        telegram_api: Rc<dyn TelegramApi>,
    ) -> Self {
        Self {
            group_repository,
            member_repository,
            platform_directory,
            telegram_api,
        }
    }

    // The full welcome goes out once, from welcome_new_group; /start only confirms registration.
    pub fn handle(&self, context: &CommandContext) -> BotResult<()> {
        let (members, usernames) = members_and_usernames(
            self.member_repository.as_ref(),
            self.platform_directory.as_ref(),
            &context.group_id,
        )?;
        let greeting = members
            .iter()
            .find(|it| it.id == context.member_id)
            .map(|it| format!(", {}", mention_name(it, &usernames)))
            .unwrap_or_default();
        let message = if members.len() < 2 {
            format!(
                "✅ You're registered{greeting}. Nobody else in the group has registered yet — ask everyone to run /start too."
            )
        } else {
            format!(
                "✅ You're registered{greeting} — I'll recognize you when you're <code>@mentioned</code> in /split.\n\nHere's who's registered already: {}\n— /members to check out members.",
                member_roster(&members, &usernames)
            )
        };
        self.telegram_api.send_message(context.chat_id, &message, None)?;
        Ok(())
    }

    pub fn welcome_new_group(&self, context: &GroupJoinContext) -> BotResult<()> {
        let group = require_group(self.group_repository.as_ref(), &context.group_id)?;
        self.telegram_api.send_message(
            context.chat_id,
            &group_welcome_text(&group.default_currency),
            Some(&commands_entry_keyboard()),
        )?;
        Ok(())
    }
}
