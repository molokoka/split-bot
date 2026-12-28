use learn_graph::ConceptStatus;
use split_telegram::learn::digest;
use split_telegram::learn::owner::{OwnerCommandHandler, OwnerRoutes, OwnerTapHandler};
use split_telegram::poll::PollLoop;

use std::cell::RefCell;
use std::rc::Rc;

use crate::support::{DECISIONS, World, concept_message};

fn with_digest() -> World {
    let w = World::new();
    w.import(&[("npm-ci", 1), ("lock-file", 3)]);
    w.poll();
    w
}

fn messages_showing(lock_file: ConceptStatus, npm_ci: ConceptStatus) -> String {
    [
        concept_message(1, "lock-file", lock_file),
        concept_message(2, "npm-ci", npm_ci),
    ]
    .join("\n")
}

#[test]
fn a_tap_stores_the_decision_and_shows_it_in_the_same_message() {
    for (label, status, _) in DECISIONS {
        let w = with_digest();

        w.owner_taps(1, label);

        assert_eq!(
            w.chat(),
            format!(
                "{}\n[alice] taps [{label}] on #1",
                messages_showing(status, ConceptStatus::Candidate)
            )
        );
        assert_eq!(w.status_of("lock-file"), status);
        assert_eq!(w.status_of("npm-ci"), ConceptStatus::Candidate);
        assert_eq!(w.api.answered_callbacks(), vec![("cbq1".to_string(), None, false)]);

        w.owner_says("/rank");
        let chat = w.chat();
        let rank = chat.split("[alice] /rank").nth(1).unwrap();
        assert_eq!(rank.contains("lock file"), status != ConceptStatus::Skipped, "{rank}");
        assert_eq!(rank.contains("100%"), status == ConceptStatus::Known, "{rank}");
    }
}

#[test]
fn another_tap_on_the_message_replaces_the_decision() {
    let w = with_digest();

    w.owner_taps(1, "Keep");
    w.owner_taps(1, "Skip");

    assert_eq!(
        w.chat(),
        format!(
            "{}\n[alice] taps [Keep] on #1\n[alice] taps [Skip] on #1",
            messages_showing(ConceptStatus::Skipped, ConceptStatus::Candidate)
        )
    );
    assert_eq!(w.status_of("lock-file"), ConceptStatus::Skipped);
}

#[test]
fn tapping_the_same_decision_again_changes_nothing() {
    let w = with_digest();

    w.owner_taps(1, "Keep");
    w.owner_taps(1, "✓ Keep");

    assert_eq!(
        w.chat(),
        format!(
            "{}\n[alice] taps [Keep] on #1\n[alice] taps [✓ Keep] on #1",
            messages_showing(ConceptStatus::Kept, ConceptStatus::Candidate)
        )
    );
    assert_eq!(w.status_of("lock-file"), ConceptStatus::Kept);
    assert_eq!(w.api.edited_rich_messages().len(), 2);
    assert_eq!(w.api.answered_callbacks(), vec![("cbq1".to_string(), None, false); 2]);
}

#[test]
fn a_tap_on_a_digest_that_is_gone_says_so() {
    for data in [
        "learn:digest:2026-12-27:1:keep",
        "learn:digest:2026-12-28:0:keep",
        "learn:digest:2026-12-28:3:keep",
        "learn:digest:2026-12-28:6:keep",
        "learn:digest:2026-12-28:-1:keep",
        "learn:digest:2026-12-28:1:maybe",
        "learn:digest:2026-12-28:1:keep:more",
        "learn:digest:2026-12-28:1",
        "learn:digest:2026-13-45:1:keep",
        "learn:digest:garbage",
        "learn:digest:",
        "learn:digest",
    ] {
        let w = with_digest();
        let before = w.vocabulary();

        w.owner_taps_data(1, data);

        assert_eq!(
            w.chat(),
            format!(
                "{}\n[alice] taps [{data}] on #1\n(alert to alice: \"This digest is no longer available.\")",
                messages_showing(ConceptStatus::Candidate, ConceptStatus::Candidate)
            )
        );
        assert!(w.api.answered_callbacks()[0].2, "{data} is an alert");
        assert_eq!(w.vocabulary(), before, "{data}");
    }
}

#[test]
fn a_decision_survives_a_failed_redraw_and_the_next_tap_shows_it() {
    let w = with_digest();
    w.api.refuses_edits.set(true);
    w.owner_taps(1, "Keep");

    assert_eq!(w.status_of("lock-file"), ConceptStatus::Kept);
    assert_eq!(w.api.answered_callbacks(), vec![("cbq1".to_string(), None, false)]);
    let undecided = messages_showing(ConceptStatus::Candidate, ConceptStatus::Candidate);
    assert_eq!(w.chat(), format!("{undecided}\n[alice] taps [Keep] on #1"));

    w.api.refuses_edits.set(false);
    w.owner_taps(1, "Keep");

    assert_eq!(
        w.chat(),
        format!(
            "{}\n[alice] taps [Keep] on #1\n[alice] taps [Keep] on #1",
            messages_showing(ConceptStatus::Kept, ConceptStatus::Candidate)
        )
    );
}

#[test]
fn an_old_message_still_decides_its_own_concept() {
    let w = with_digest();
    w.set_time("2026-12-29T07:00:00Z");
    w.import(&[("zod", 50), ("semver", 40)]);
    w.poll();
    assert_eq!(w.concepts_in_chat(), vec!["lock file", "npm ci", "zod", "semver"]);

    w.owner_taps(1, "Keep");
    w.owner_taps(3, "Skip");

    let statuses = ["lock-file", "npm-ci", "zod", "semver"].map(|it| w.status_of(it));
    assert_eq!(
        statuses,
        [
            ConceptStatus::Kept,
            ConceptStatus::Candidate,
            ConceptStatus::Skipped,
            ConceptStatus::Candidate
        ]
    );
    assert_eq!(
        w.concepts_in_chat(),
        vec!["lock file — kept", "npm ci", "zod — skipped", "semver"]
    );
}

#[test]
fn after_any_taps_every_message_shows_what_is_stored() {
    let taps: Vec<(usize, usize)> = (0..2).flat_map(|message| (0..3).map(move |it| (message, it))).collect();
    for first in &taps {
        for second in &taps {
            for third in &taps {
                let w = with_digest();
                let mut expected = [ConceptStatus::Candidate; 2];
                for (message, decision) in [first, second, third] {
                    let (label, status, _) = DECISIONS[*decision];
                    let mark = if expected[*message] == status { "✓ " } else { "" };
                    w.owner_taps([1, 2][*message], &format!("{mark}{label}"));
                    expected[*message] = status;

                    let stored = [w.status_of("lock-file"), w.status_of("npm-ci")];
                    assert_eq!(stored, expected);
                    let chat = w.chat();
                    let messages = chat.split("\n[alice]").next().unwrap();
                    assert_eq!(messages, messages_showing(stored[0], stored[1]));
                }
            }
        }
    }
}

fn recording_tap(calls: &Rc<RefCell<Vec<String>>>, name: &'static str) -> OwnerTapHandler {
    let calls = calls.clone();
    Box::new(move |tap| {
        calls
            .borrow_mut()
            .push(format!("{name}({}, {}, {})", tap.chat_id, tap.message_id, tap.data));
        Ok(())
    })
}

fn recording_command(calls: &Rc<RefCell<Vec<String>>>, name: &'static str) -> OwnerCommandHandler {
    let calls = calls.clone();
    Box::new(move |command| {
        calls
            .borrow_mut()
            .push(format!("{name}({}, {})", command.chat_id, command.args));
        Ok(())
    })
}

#[test]
fn each_owner_command_and_button_reaches_its_own_handler() {
    let w = World::new();
    let calls = Rc::new(RefCell::new(Vec::new()));
    let routes = OwnerRoutes::new(&w.learn())
        .on_command("rank", recording_command(&calls, "rank"))
        .on_command("review", recording_command(&calls, "review"))
        .on_callback("digest", recording_tap(&calls, "digest"))
        .on_callback("card", recording_tap(&calls, "card"));
    w.run_bot(PollLoop::new(w.api.clone(), w.split_router().with_owner_routes(routes)));

    w.owner_says("/review now please");
    w.owner_says("/rank@split_bot");
    w.owner_taps_data(5, "learn:card:7:good");
    w.owner_taps_data(6, "learn:digest:2026-12-28:3:keep");

    assert_eq!(
        calls.take(),
        vec![
            "review(1, now please)",
            "rank(1, )",
            "card(1, 5, 7:good)",
            "digest(1, 6, 2026-12-28:3:keep)"
        ]
    );
    assert!(w.api.sent_messages().is_empty());
}

#[test]
fn a_learn_button_nobody_handles_says_so_and_never_reaches_the_split_flow() {
    let calls = Rc::new(RefCell::new(Vec::new()));
    for data in ["learn:card:7:good", "learn:nosuch:1", "learn:"] {
        let w = with_digest();
        w.owner_taps_data(1, data);

        assert_eq!(
            w.chat_tail(1),
            "(alert to alice: \"This message is no longer available.\")",
            "{data}"
        );
        assert_eq!(w.api.answered_callbacks().len(), 1, "{data}");
        assert!(w.api.answered_callbacks()[0].2, "{data}");
        let groups: i64 = w.db.query_row("SELECT COUNT(*) FROM group_", [], |r| r.get(0)).unwrap();
        assert_eq!(groups, 0, "{data}");
    }

    let w = World::new();
    let routes = OwnerRoutes::new(&w.learn())
        .on_callback("digest", digest::tap(&w.learn()))
        .on_callback("card", recording_tap(&calls, "card"));
    w.run_bot(PollLoop::new(w.api.clone(), w.split_router().with_owner_routes(routes)));
    w.owner_taps_data(1, "learn:card:7:good");
    assert_eq!(calls.take(), vec!["card(1, 1, 7:good)"]);
}
