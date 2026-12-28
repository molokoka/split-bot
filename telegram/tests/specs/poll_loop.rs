use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;

use split_telegram::BotError;
use split_telegram::api::TelegramApi;
use split_telegram::api::{TgChat, TgMessage, TgUpdate, TgUser};
use split_telegram::commands::{HELP_TEXT, HelpCommand};
use split_telegram::learn::daily::{DailyJob, DailyJobs, JobOutcome};
use split_telegram::poll::{PollLoop, PollOutcome, Shutdown};
use split_telegram::router::{CommandHandler, CommandRouter};

use crate::support::{FakeTelegramApi, World};

fn an_update(id: i64, text: &str) -> TgUpdate {
    TgUpdate {
        update_id: id,
        message: Some(TgMessage {
            message_id: id,
            from: Some(TgUser {
                id: 1,
                first_name: "Alice".into(),
                username: None,
            }),
            chat: TgChat {
                id: -1,
                chat_type: "group".into(),
            },
            text: Some(text.into()),
            reply_to_message: None,
        }),
        callback_query: None,
        my_chat_member: None,
    }
}

fn help(api: &Rc<FakeTelegramApi>) -> CommandHandler {
    let command = HelpCommand::new(api.clone());
    Box::new(move |context| command.handle(context))
}

fn router(w: &World, extra: Vec<(&str, CommandHandler)>) -> CommandRouter {
    let mut handlers: HashMap<String, CommandHandler> = HashMap::from([("help".to_string(), help(&w.api))]);
    handlers.extend(extra.into_iter().map(|(name, handler)| (name.to_string(), handler)));
    CommandRouter::new(w.resolver.clone(), handlers)
}

#[test]
fn dispatches_every_update_returned_and_advances_the_offset_past_the_last_one() {
    let w = World::new();
    let mut poll_loop = PollLoop::new(w.api.clone(), router(&w, vec![]));

    *w.api.updates_to_return.borrow_mut() = vec![an_update(5, "/help"), an_update(6, "/help")];
    poll_loop.poll_once(30);

    assert_eq!(w.api.sent_messages().len(), 2);
    assert_eq!(poll_loop.offset(), Some(7));

    *w.api.updates_to_return.borrow_mut() = vec![];
    poll_loop.poll_once(30);

    assert_eq!(w.api.sent_messages().len(), 2);
    assert_eq!(*w.api.get_updates_offsets.borrow(), vec![None, Some(7)]);
}

#[test]
fn one_handlers_error_doesnt_stop_the_rest_of_the_batch_from_being_processed() {
    let w = World::new();
    let boom: CommandHandler = Box::new(|_| Err(BotError::Invalid("simulated failure".into())));
    let mut poll_loop = PollLoop::new(w.api.clone(), router(&w, vec![("boom", boom)]));

    *w.api.updates_to_return.borrow_mut() = vec![an_update(1, "/boom"), an_update(2, "/help")];
    poll_loop.poll_once(30);

    assert_eq!(w.api.sent_messages(), vec![(-1, HELP_TEXT.to_string())]);
    assert_eq!(poll_loop.offset(), Some(3));
}

#[test]
fn one_handlers_panic_doesnt_stop_the_rest_of_the_batch_from_being_processed() {
    let w = World::new();
    let boom: CommandHandler = Box::new(|_| panic!("simulated panic"));
    let mut poll_loop = PollLoop::new(w.api.clone(), router(&w, vec![("boom", boom)]));

    *w.api.updates_to_return.borrow_mut() = vec![an_update(1, "/boom"), an_update(2, "/help")];
    poll_loop.poll_once(30);

    assert_eq!(w.api.sent_messages(), vec![(-1, HELP_TEXT.to_string())]);
    assert_eq!(poll_loop.offset(), Some(3));
}

#[test]
fn a_get_updates_failure_doesnt_crash_the_loop_and_the_next_poll_can_still_succeed() {
    let w = World::new();
    let mut poll_loop = PollLoop::new(w.api.clone(), router(&w, vec![]));

    *w.api.get_updates_error.borrow_mut() = Some("simulated network failure".into());
    poll_loop.poll_once(30);

    *w.api.get_updates_error.borrow_mut() = None;
    *w.api.updates_to_return.borrow_mut() = vec![an_update(1, "/help")];
    poll_loop.poll_once(30);

    assert_eq!(w.api.sent_messages(), vec![(-1, HELP_TEXT.to_string())]);
}

#[test]
fn a_shutdown_requested_while_waiting_for_updates_lets_the_process_exit_at_once() {
    assert!(Shutdown::new().request());
}

#[test]
fn a_shutdown_requested_mid_batch_finishes_the_current_update_confirms_it_and_stops() {
    let w = World::new();
    let shutdown = Shutdown::new();
    let requester = shutdown.clone();
    let api = w.api.clone();
    let stop: CommandHandler = Box::new(move |_| {
        assert!(
            !requester.request(),
            "an update is in flight, so the process must not exit yet"
        );
        api.send_message(-1, "finished", None).map(|_| ()).map_err(Into::into)
    });
    let mut poll_loop = PollLoop::new(w.api.clone(), router(&w, vec![("stop", stop)])).with_shutdown(shutdown);

    *w.api.updates_to_return.borrow_mut() = vec![an_update(1, "/stop"), an_update(2, "/help")];
    let outcome = poll_loop.poll_once(30);

    assert_eq!(outcome, PollOutcome::Stopped);
    assert_eq!(w.api.sent_messages(), vec![(-1, "finished".to_string())]);
    assert_eq!(*w.api.get_updates_offsets.borrow(), vec![None, Some(2)]);
    assert_eq!(*w.api.get_updates_timeouts.borrow(), vec![30, 0]);
}

#[test]
fn a_shutdown_requested_between_polls_confirms_the_last_batch_and_stops_without_waiting() {
    let w = World::new();
    let shutdown = Shutdown::new();
    let mut poll_loop = PollLoop::new(w.api.clone(), router(&w, vec![])).with_shutdown(shutdown.clone());

    *w.api.updates_to_return.borrow_mut() = vec![an_update(4, "/help")];
    assert_eq!(poll_loop.poll_once(30), PollOutcome::Continue);
    shutdown.request();
    *w.api.updates_to_return.borrow_mut() = vec![an_update(5, "/help")];

    assert_eq!(poll_loop.poll_once(30), PollOutcome::Stopped);
    assert_eq!(w.api.sent_messages().len(), 1);
    assert_eq!(*w.api.get_updates_offsets.borrow(), vec![None, Some(5)]);
    assert_eq!(*w.api.get_updates_timeouts.borrow(), vec![30, 0]);
}

fn counting_job(runs: &Rc<Cell<u32>>) -> DailyJob {
    let runs = runs.clone();
    Box::new(move |_| {
        runs.set(runs.get() + 1);
        Ok(JobOutcome::NothingYet)
    })
}

#[test]
fn a_failing_daily_job_stops_neither_the_updates_nor_the_other_jobs() {
    let w = World::new();
    let runs = Rc::new(Cell::new(0));
    let failing: DailyJob = Box::new(|_| Err(BotError::Invalid("simulated failure".into())));
    let panicking: DailyJob = Box::new(|_| panic!("simulated panic"));
    let jobs = DailyJobs::new(&w.learn())
        .every_day("failing", 0, failing)
        .every_day("panicking", 0, panicking)
        .every_day("good", 0, counting_job(&runs));
    let mut poll_loop = PollLoop::new(w.api.clone(), router(&w, vec![])).with_daily_jobs(jobs);

    for id in 1..=2 {
        *w.api.updates_to_return.borrow_mut() = vec![an_update(id, "/help")];
        assert_eq!(poll_loop.poll_once(30), PollOutcome::Continue);
    }

    assert_eq!(runs.get(), 2);
    assert_eq!(w.api.sent_messages().len(), 2);
    assert_eq!(poll_loop.offset(), Some(3));
}

#[test]
fn daily_jobs_are_skipped_once_a_stop_was_requested() {
    let w = World::new();
    let runs = Rc::new(Cell::new(0));
    let shutdown = Shutdown::new();
    let requester = shutdown.clone();
    let stop: CommandHandler = Box::new(move |_| {
        requester.request();
        Ok(())
    });
    let jobs = DailyJobs::new(&w.learn()).every_day("good", 0, counting_job(&runs));
    let mut poll_loop = PollLoop::new(w.api.clone(), router(&w, vec![("stop", stop)]))
        .with_shutdown(shutdown)
        .with_daily_jobs(jobs);

    assert_eq!(poll_loop.poll_once(30), PollOutcome::Continue);
    assert_eq!(runs.get(), 1);
    *w.api.updates_to_return.borrow_mut() = vec![an_update(1, "/stop")];
    assert_eq!(poll_loop.poll_once(30), PollOutcome::Stopped);
    assert_eq!(runs.get(), 1);
}

#[test]
fn a_stop_requested_while_a_daily_job_runs_waits_for_it() {
    let w = World::new();
    let shutdown = Shutdown::new();
    let requester = shutdown.clone();
    let may_exit_at_once = Rc::new(Cell::new(None));
    let answer = may_exit_at_once.clone();
    let job: DailyJob = Box::new(move |_| {
        answer.set(Some(requester.request()));
        Ok(JobOutcome::Done)
    });
    let jobs = DailyJobs::new(&w.learn()).every_day("job", 0, job);
    let mut poll_loop = PollLoop::new(w.api.clone(), router(&w, vec![]))
        .with_shutdown(shutdown)
        .with_daily_jobs(jobs);

    poll_loop.poll_once(30);

    assert_eq!(may_exit_at_once.get(), Some(false));
    assert_eq!(poll_loop.poll_once(30), PollOutcome::Stopped);
}
