use std::cell::{Cell, RefCell};
use std::rc::Rc;

use split_telegram::BotError;
use split_telegram::learn::daily::{DailyJob, DailyJobs, JobOutcome};
use time::OffsetDateTime;

use crate::support::{World, at};

type Calls = Rc<RefCell<Vec<String>>>;

#[derive(Clone, Copy, Debug)]
enum Ending {
    Returns(JobOutcome),
    Fails,
    Panics,
}

fn recording_job(calls: &Calls, name: &'static str, ending: Ending) -> DailyJob {
    let calls = calls.clone();
    Box::new(move |day| {
        calls.borrow_mut().push(format!("{name} {day}"));
        match ending {
            Ending::Returns(outcome) => Ok(outcome),
            Ending::Fails => Err(BotError::Invalid("simulated failure".into())),
            Ending::Panics => panic!("simulated panic"),
        }
    })
}

#[test]
fn two_daily_jobs_keep_their_own_hours_and_days() {
    let w = World::new();
    let calls = Calls::default();
    let done = Ending::Returns(JobOutcome::Done);
    let mut jobs = DailyJobs::new(&w.learn())
        .every_day("late", 9, recording_job(&calls, "late", done))
        .every_day("early", 7, recording_job(&calls, "early", done));

    for (instant, expected) in [
        ("2026-12-28T06:59:59Z", vec![]),
        ("2026-12-28T07:00:00Z", vec!["early 2026-12-28"]),
        ("2026-12-28T08:59:59Z", vec![]),
        ("2026-12-28T09:00:00Z", vec!["late 2026-12-28"]),
        ("2026-12-28T23:59:59Z", vec![]),
        ("2026-12-29T07:00:00Z", vec!["early 2026-12-29"]),
        ("2026-12-29T09:00:00Z", vec!["late 2026-12-29"]),
    ] {
        w.set_time(instant);
        jobs.run_due();
        assert_eq!(calls.take(), expected, "{instant}");
    }
}

#[test]
fn a_jobs_outcome_decides_when_it_runs_again() {
    let rounds = [
        "2026-12-28T07:00:00Z",
        "2026-12-28T07:00:30Z",
        "2026-12-28T07:09:59Z",
        "2026-12-28T07:10:00Z",
        "2026-12-29T06:59:59Z",
        "2026-12-29T07:00:00Z",
    ];
    for (ending, expected) in [
        (Ending::Returns(JobOutcome::Done), [1, 0, 0, 0, 0, 1]),
        (Ending::Returns(JobOutcome::NothingYet), [1, 1, 1, 1, 0, 1]),
        (Ending::Fails, [1, 0, 0, 1, 0, 1]),
        (Ending::Panics, [1, 0, 0, 1, 0, 1]),
    ] {
        let w = World::new();
        let calls = Calls::default();
        let mut jobs = DailyJobs::new(&w.learn()).every_day("job", 7, recording_job(&calls, "job", ending));
        let counts = rounds.map(|instant| {
            w.set_time(instant);
            jobs.run_due();
            calls.take().len()
        });
        assert_eq!(counts, expected, "{ending:?}");
    }
}

#[test]
fn the_wait_after_an_error_starts_when_the_job_failed() {
    let w = World::new();
    let calls = Rc::new(Cell::new(0));
    let (counter, time) = (calls.clone(), w.time.clone());
    let slow_failure: DailyJob = Box::new(move |_| {
        counter.set(counter.get() + 1);
        time.set(time.get() + time::Duration::seconds(30));
        Err(BotError::Invalid("simulated timeout".into()))
    });
    let mut jobs = DailyJobs::new(&w.learn()).every_day("job", 7, slow_failure);

    let counts = ["2026-12-28T07:00:00Z", "2026-12-28T07:10:29Z", "2026-12-28T07:10:30Z"].map(|instant| {
        w.set_time(instant);
        jobs.run_due();
        calls.get()
    });

    assert_eq!(counts, [1, 1, 2]);
}

#[test]
fn a_restart_forgets_the_wait_after_an_error() {
    let w = World::new();
    let calls = Calls::default();
    for _ in 0..2 {
        DailyJobs::new(&w.learn())
            .every_day("job", 7, recording_job(&calls, "job", Ending::Fails))
            .run_due();
    }

    assert_eq!(calls.take().len(), 2);
}

#[test]
fn hours_and_days_are_utc_whatever_offset_the_clock_has() {
    let w = World::new();
    let calls = Calls::default();
    let mut jobs = DailyJobs::new(&w.learn()).every_day(
        "job",
        7,
        recording_job(&calls, "job", Ending::Returns(JobOutcome::Done)),
    );
    let in_paris = |utc: &str| -> OffsetDateTime { at(utc).to_offset(time::macros::offset!(+1)) };

    w.time.set(in_paris("2026-12-28T06:30:00Z"));
    jobs.run_due();
    assert_eq!(calls.take(), Vec::<String>::new());
    w.time.set(in_paris("2026-12-28T23:30:00Z"));
    jobs.run_due();
    assert_eq!(calls.take(), vec!["job 2026-12-28"]);
}

#[test]
fn jobs_due_together_run_in_the_order_they_were_registered() {
    for first in [Ending::Returns(JobOutcome::Done), Ending::Fails, Ending::Panics] {
        let w = World::new();
        let calls = Calls::default();
        DailyJobs::new(&w.learn())
            .every_day("first", 7, recording_job(&calls, "first", first))
            .every_day(
                "second",
                7,
                recording_job(&calls, "second", Ending::Returns(JobOutcome::Done)),
            )
            .run_due();

        assert_eq!(calls.take(), vec!["first 2026-12-28", "second 2026-12-28"], "{first:?}");
    }
}
