use std::collections::HashMap;
use std::rc::Rc;

use anyhow::{Context, anyhow};
use signal_hook::consts::{SIGINT, SIGTERM};
use signal_hook::iterator::Signals;
use split_storage::{
    SqliteExpenseRepository, SqliteGroupRepository, SqliteMemberRepository, SqlitePlatformDirectory,
    SqliteSettlementRepository, SqliteSplitFlowStateRepository, connect_database_from_env,
};
use split_telegram::BotResult;
use split_telegram::api::TelegramApi;
use split_telegram::commands::{
    ADD_TO_GROUP_DEEP_LINK_PAYLOAD, BalanceCommand, BalancesCommand, COMMANDS_ADVANCED_CALLBACK_DATA,
    COMMANDS_BALANCE_CALLBACK_DATA, COMMANDS_CALLBACK_DATA, COMMANDS_SETTLE_CALLBACK_DATA,
    COMMANDS_SPLIT_CALLBACK_DATA, CommandsCommand, CurrencyCommand, DeleteExpenseCommand, DmFallbackCommand,
    DmStartCommand, ExpensesCommand, HelpCommand, HistoryCommand, MembersCommand, SettleCommand, SettleSuggestCommand,
    SettlementsCommand, SplitExpenseCommand, StartCommand, bot_commands,
};
use split_telegram::http_api::HttpTelegramApi;
use split_telegram::identity::IdentityResolver;
use split_telegram::learn::daily::{DailyJobs, daily_hour};
use split_telegram::learn::owner::{OwnerRoutes, owner_id};
use split_telegram::learn::{Learn, digest, rank, review};
use split_telegram::poll::{PollLoop, PollOutcome, Shutdown, telegram_api_base_url};
use split_telegram::router::{
    CallbackContext, CallbackHandler, CallbackRouting, CommandContext, CommandHandler, CommandRouter, DmCommandContext,
    DmCommandHandler, DmRouting, GroupJoinContext, GroupJoinHandler, ReplyRouting,
};
use split_telegram::splitflow::{
    SplitDraftReplyHandler, SplitFlowCallbackHandler, SplitFlowReplyHandler, SplitFlowStarter, SplitState,
    SplitStateStore,
};
use time::OffsetDateTime;

fn required_env(name: &str) -> anyhow::Result<String> {
    std::env::var(name).map_err(|_| anyhow!("{name} environment variable is required"))
}

fn on_command<C: 'static>(command: Rc<C>, handle: fn(&C, &CommandContext) -> BotResult<()>) -> CommandHandler {
    Box::new(move |context| handle(&command, context))
}

fn on_callback<C: 'static>(command: Rc<C>, handle: fn(&C, &CallbackContext) -> BotResult<()>) -> CallbackHandler {
    Box::new(move |context| handle(&command, context))
}

fn on_join<C: 'static>(command: Rc<C>, handle: fn(&C, &GroupJoinContext) -> BotResult<()>) -> GroupJoinHandler {
    Box::new(move |context| handle(&command, context))
}

fn on_dm<C: 'static>(command: Rc<C>, handle: fn(&C, &DmCommandContext) -> BotResult<()>) -> DmCommandHandler {
    Box::new(move |context| handle(&command, context))
}

fn main() -> anyhow::Result<()> {
    let bot_token = required_env("TELEGRAM_BOT_TOKEN")?;
    let bot_username = required_env("TELEGRAM_BOT_USERNAME")?;
    let owner_id = owner_id(|name| std::env::var(name).ok())?;
    let daily_hour = daily_hour(|name| std::env::var(name).ok())?;

    // As PID 1 the process gets no default SIGTERM action, so without this every pod stop waits out the grace period.
    let shutdown = Shutdown::new();
    let mut signals = Signals::new([SIGTERM, SIGINT]).context("installing the signal handler")?;
    let on_signal = shutdown.clone();
    std::thread::spawn(move || {
        for _ in signals.forever() {
            if on_signal.request() {
                std::process::exit(0);
            }
        }
    });

    let db = connect_database_from_env().context("opening the database")?;
    let member_repository = Rc::new(SqliteMemberRepository::new(db.clone()));
    let group_repository = Rc::new(SqliteGroupRepository::new(db.clone()));
    let expense_repository = Rc::new(SqliteExpenseRepository::new(db.clone()));
    let settlement_repository = Rc::new(SqliteSettlementRepository::new(db.clone()));
    let platform_directory = Rc::new(SqlitePlatformDirectory::new(db.clone()));

    let base_url = telegram_api_base_url(|name| std::env::var(name).ok());
    let telegram_api: Rc<dyn TelegramApi> = Rc::new(HttpTelegramApi::new(&bot_token, &base_url));
    let identity_resolver = Rc::new(IdentityResolver::new(
        platform_directory.clone(),
        member_repository.clone(),
        group_repository.clone(),
    ));
    let split_state_store = Rc::new(SplitStateStore::new(Rc::new(SqliteSplitFlowStateRepository::new(
        db.clone(),
    ))));
    let flow_starter = Rc::new(SplitFlowStarter::new(
        split_state_store.clone(),
        member_repository.clone(),
        platform_directory.clone(),
        expense_repository.clone(),
        telegram_api.clone(),
    ));
    let split_flow_callback_handler = SplitFlowCallbackHandler::new(
        split_state_store.clone(),
        member_repository.clone(),
        expense_repository.clone(),
        platform_directory.clone(),
        telegram_api.clone(),
    );
    let split_flow_reply_handler = SplitFlowReplyHandler::new(
        split_state_store.clone(),
        member_repository.clone(),
        platform_directory.clone(),
        telegram_api.clone(),
    );
    let split_draft_reply_handler = SplitDraftReplyHandler::new(
        split_state_store.clone(),
        member_repository.clone(),
        platform_directory.clone(),
        telegram_api.clone(),
        flow_starter.clone(),
        identity_resolver.clone(),
    );
    let start_command = Rc::new(StartCommand::new(
        group_repository.clone(),
        member_repository.clone(),
        platform_directory.clone(),
        telegram_api.clone(),
    ));
    let dm_start_command = Rc::new(DmStartCommand::new(&bot_username, telegram_api.clone()));
    let split_expense_command = Rc::new(SplitExpenseCommand::new(
        platform_directory.clone(),
        group_repository.clone(),
        member_repository.clone(),
        identity_resolver.clone(),
        telegram_api.clone(),
        split_state_store.clone(),
        flow_starter.clone(),
    ));
    let balance_command = Rc::new(BalanceCommand::new(
        group_repository.clone(),
        member_repository.clone(),
        expense_repository.clone(),
        settlement_repository.clone(),
        platform_directory.clone(),
        telegram_api.clone(),
    ));
    let settle_command = Rc::new(SettleCommand::new(
        platform_directory.clone(),
        group_repository.clone(),
        settlement_repository.clone(),
        telegram_api.clone(),
    ));
    let commands_command = Rc::new(CommandsCommand::new(
        telegram_api.clone(),
        balance_command.clone(),
        settle_command.clone(),
        split_expense_command.clone(),
    ));

    let start_in_group = start_command.clone();
    let handlers: HashMap<String, CommandHandler> = [
        (
            "start",
            // Telegram's "Add to Group" link sends /start with this payload; the join event already welcomed the group.
            Box::new(move |context: &CommandContext| {
                if context.args == ADD_TO_GROUP_DEEP_LINK_PAYLOAD {
                    Ok(())
                } else {
                    start_in_group.handle(context)
                }
            }) as CommandHandler,
        ),
        (
            "help",
            on_command(Rc::new(HelpCommand::new(telegram_api.clone())), HelpCommand::handle),
        ),
        (
            "commands",
            on_command(commands_command.clone(), CommandsCommand::handle),
        ),
        (
            "currency",
            on_command(
                Rc::new(CurrencyCommand::new(group_repository.clone(), telegram_api.clone())),
                CurrencyCommand::handle,
            ),
        ),
        (
            "members",
            on_command(
                Rc::new(MembersCommand::new(
                    member_repository.clone(),
                    platform_directory.clone(),
                    telegram_api.clone(),
                )),
                MembersCommand::handle,
            ),
        ),
        (
            "split",
            on_command(split_expense_command.clone(), SplitExpenseCommand::handle),
        ),
        (
            "delete",
            on_command(
                Rc::new(DeleteExpenseCommand::new(
                    group_repository.clone(),
                    expense_repository.clone(),
                    telegram_api.clone(),
                )),
                DeleteExpenseCommand::handle,
            ),
        ),
        (
            "expenses",
            on_command(
                Rc::new(ExpensesCommand::new(
                    group_repository.clone(),
                    member_repository.clone(),
                    expense_repository.clone(),
                    platform_directory.clone(),
                    telegram_api.clone(),
                    split_state_store.clone(),
                )),
                ExpensesCommand::handle,
            ),
        ),
        ("balance", on_command(balance_command.clone(), BalanceCommand::handle)),
        (
            "balances",
            on_command(
                Rc::new(BalancesCommand::new(
                    group_repository.clone(),
                    member_repository.clone(),
                    expense_repository.clone(),
                    settlement_repository.clone(),
                    platform_directory.clone(),
                    telegram_api.clone(),
                )),
                BalancesCommand::handle,
            ),
        ),
        ("settle", on_command(settle_command.clone(), SettleCommand::handle)),
        (
            "settle_suggest",
            on_command(
                Rc::new(SettleSuggestCommand::new(
                    group_repository.clone(),
                    member_repository.clone(),
                    expense_repository.clone(),
                    settlement_repository.clone(),
                    platform_directory.clone(),
                    telegram_api.clone(),
                )),
                SettleSuggestCommand::handle,
            ),
        ),
        (
            "settlements",
            on_command(
                Rc::new(SettlementsCommand::new(
                    group_repository.clone(),
                    member_repository.clone(),
                    settlement_repository.clone(),
                    platform_directory.clone(),
                    telegram_api.clone(),
                )),
                SettlementsCommand::handle,
            ),
        ),
        (
            "history",
            on_command(
                Rc::new(HistoryCommand::new(
                    group_repository.clone(),
                    member_repository.clone(),
                    expense_repository.clone(),
                    settlement_repository.clone(),
                    platform_directory.clone(),
                    telegram_api.clone(),
                )),
                HistoryCommand::handle,
            ),
        ),
    ]
    .into_iter()
    .map(|(name, handler)| (name.to_string(), handler))
    .collect();

    let static_callbacks: HashMap<String, CallbackHandler> = [
        (
            COMMANDS_CALLBACK_DATA,
            on_callback(commands_command.clone(), CommandsCommand::handle_welcome_callback),
        ),
        (
            COMMANDS_ADVANCED_CALLBACK_DATA,
            on_callback(commands_command.clone(), CommandsCommand::handle_advanced_callback),
        ),
        (
            COMMANDS_SPLIT_CALLBACK_DATA,
            on_callback(commands_command.clone(), CommandsCommand::handle_split_callback),
        ),
        (
            COMMANDS_BALANCE_CALLBACK_DATA,
            on_callback(commands_command.clone(), CommandsCommand::handle_balance_callback),
        ),
        (
            COMMANDS_SETTLE_CALLBACK_DATA,
            on_callback(commands_command.clone(), CommandsCommand::handle_settle_callback),
        ),
    ]
    .into_iter()
    .map(|(data, handler)| (data.to_string(), handler))
    .collect();

    let reply_store = split_state_store.clone();
    let tracked_store = split_state_store.clone();
    let reply = ReplyRouting {
        handler: Some(Box::new(move |context| {
            match reply_store.find(context.chat_id, context.reply_to_message_id)? {
                Some(SplitState::Draft(_)) => split_draft_reply_handler.handle(context),
                Some(SplitState::Split(_)) => split_flow_reply_handler.handle(context),
                None => Ok(()),
            }
        })),
        is_tracked: Box::new(move |chat_id, message_id| Ok(tracked_store.find(chat_id, message_id)?.is_some())),
    };
    let dm_handlers: HashMap<String, DmCommandHandler> = [
        (
            "start".to_string(),
            on_dm(dm_start_command.clone(), DmStartCommand::handle),
        ),
        (
            "help".to_string(),
            on_dm(dm_start_command.clone(), DmStartCommand::handle),
        ),
    ]
    .into_iter()
    .collect();

    let mut router = CommandRouter::new(identity_resolver.clone(), handlers)
        .with_callbacks(CallbackRouting {
            flow_handler: Some(on_callback(
                Rc::new(split_flow_callback_handler),
                SplitFlowCallbackHandler::handle,
            )),
            static_handlers: static_callbacks,
        })
        .with_reply(reply)
        .with_dm(DmRouting {
            handlers: dm_handlers,
            fallback_handler: Some(on_dm(
                Rc::new(DmFallbackCommand::new(&bot_username, telegram_api.clone())),
                DmFallbackCommand::handle,
            )),
        })
        .with_group_join_handler(on_join(start_command.clone(), StartCommand::welcome_new_group));
    let learn = owner_id.map(|owner_id| Learn {
        db: db.clone(),
        telegram_api: telegram_api.clone(),
        clock: Rc::new(OffsetDateTime::now_utc),
        owner_id,
    });
    if let Some(learn) = &learn {
        router = router.with_owner_routes(
            OwnerRoutes::new(learn)
                .on_command("rank", rank::command(learn))
                .on_command("review", review::command(learn))
                .on_callback(digest::CALLBACK_PREFIX, digest::tap(learn))
                .on_callback(review::CALLBACK_PREFIX, review::tap(learn)),
        );
    }
    let mut poll_loop = PollLoop::new(telegram_api.clone(), router).with_shutdown(shutdown);
    if let Some(learn) = &learn {
        poll_loop = poll_loop.with_daily_jobs(
            DailyJobs::new(learn)
                .every_day(digest::DIGEST_JOB, daily_hour, digest::job(learn))
                .every_day(review::CARDS_JOB, daily_hour, review::job(learn)),
        );
    }

    // The e2e overlay relies on the process exiting when Telegram can't be reached at startup.
    telegram_api
        .set_my_commands(&bot_commands())
        .context("registering the bot's commands")?;

    println!("Bot started, polling for updates...");
    while poll_loop.poll_once(30) == PollOutcome::Continue {}
    Ok(())
}
