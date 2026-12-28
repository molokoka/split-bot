mod common;

use common::{PROJECT, SESSION, Transcripts, assistant, assistant_blocks, at, queued_mid_turn, typed, user, with};
use serde_json::json;

fn answers(transcripts: &Transcripts) -> Vec<String> {
    transcripts
        .exchanges()
        .into_iter()
        .map(|exchange| exchange.answer)
        .collect()
}

#[test]
fn describes_where_and_when_a_question_was_asked() {
    let transcripts = Transcripts::of(&[at(typed("what is a crate?"), "2026-12-26T18:30:52.417Z")]);
    let exchange = &transcripts.exchanges()[0];
    assert_eq!(exchange.session_id, SESSION);
    assert_eq!(exchange.project, PROJECT);
    assert_eq!(exchange.asked_at, "2026-12-26T18:30:52Z");
}

#[test]
fn joins_the_text_blocks_of_the_answer() {
    let transcripts = Transcripts::of(&[
        typed("what is a crate?"),
        assistant_blocks(json!([{ "type": "thinking", "thinking": "hm" }, { "type": "text", "text": "Let me look." }])),
        assistant_blocks(json!([{ "type": "tool_use", "id": "t1", "name": "Bash", "input": {} }])),
        user(json!([{ "type": "tool_result", "tool_use_id": "t1", "content": "output" }])),
        assistant("A crate is a compilation unit."),
    ]);
    assert_eq!(
        answers(&transcripts),
        ["Let me look.\n\nA crate is a compilation unit."]
    );
}

#[test]
fn ends_the_answer_at_the_next_message_i_typed() {
    let transcripts = Transcripts::of(&[
        typed("what is a crate?"),
        assistant("A unit."),
        typed("ok thanks"),
        assistant("Welcome."),
    ]);
    assert_eq!(answers(&transcripts), ["A unit."]);
}

#[test]
fn ends_the_answer_at_a_message_queued_while_the_assistant_was_working() {
    let transcripts = Transcripts::of(&[
        typed("what is a crate?"),
        assistant("A unit."),
        queued_mid_turn("now add one"),
        assistant("Added."),
    ]);
    assert_eq!(answers(&transcripts), ["A unit."]);
}

#[test]
fn ends_the_answer_at_a_slash_command() {
    let transcripts = Transcripts::of(&[
        typed("what is a crate?"),
        assistant("A unit."),
        user(json!("<command-name>/build</command-name>")),
        assistant("Building."),
    ]);
    assert_eq!(answers(&transcripts), ["A unit."]);
}

#[test]
fn continues_the_answer_after_a_notification() {
    let transcripts = Transcripts::of(&[
        typed("what is a crate?"),
        assistant("Searching."),
        with(
            user(json!("<task-notification>done</task-notification>")),
            "promptSource",
            json!("system"),
        ),
        assistant("A unit."),
    ]);
    assert_eq!(answers(&transcripts), ["Searching.\n\nA unit."]);
}

#[test]
fn leaves_sidechain_text_out_of_the_answer() {
    let transcripts = Transcripts::of(&[
        typed("what is a crate?"),
        with(assistant("Subagent talk."), "isSidechain", json!(true)),
        assistant("A unit."),
    ]);
    assert_eq!(answers(&transcripts), ["A unit."]);
}

#[test]
fn cuts_the_answer_at_6000_characters() {
    let transcripts = Transcripts::of(&[typed("what is a crate?"), assistant(&"é".repeat(6_001))]);
    assert_eq!(answers(&transcripts), ["é".repeat(6_000)]);
}

#[test]
fn keeps_a_question_that_got_no_answer() {
    assert_eq!(answers(&Transcripts::of(&[typed("what is a crate?")])), [""]);
}

#[test]
fn numbers_the_kept_exchanges_of_each_session() {
    let mut transcripts = Transcripts::new();
    transcripts.session("session-a", &[typed("what is a?"), typed("do it"), typed("what is b?")]);
    transcripts.session("session-b", &[typed("what is c?")]);
    let positions: Vec<_> = transcripts
        .exchanges()
        .into_iter()
        .map(|e| (e.question, e.position))
        .collect();
    assert_eq!(
        positions,
        [
            ("what is a?".into(), 0),
            ("what is b?".into(), 1),
            ("what is c?".into(), 0)
        ]
    );
}

#[test]
fn counts_earlier_days_in_the_position() {
    let transcripts = Transcripts::of(&[at(typed("what is a?"), "2026-12-25T10:00:00.000Z"), typed("what is b?")]);
    let exchanges = transcripts.exchanges();
    assert_eq!((exchanges.len(), exchanges[0].position), (1, 1));
}

#[test]
fn keeps_only_questions_asked_on_the_utc_day() {
    let transcripts = Transcripts::of(&[
        at(typed("too early?"), "2026-12-25T23:59:59.999Z"),
        at(typed("first?"), "2026-12-26T00:00:00.000Z"),
        at(typed("last?"), "2026-12-27T01:59:59.999+02:00"),
        at(typed("too late?"), "2026-12-27T00:00:00.000Z"),
    ]);
    assert_eq!(transcripts.questions(), ["first?", "last?"]);
}

#[test]
fn keeps_an_answer_that_runs_past_midnight() {
    let transcripts = Transcripts::of(&[
        at(typed("what is a crate?"), "2026-12-26T23:59:59.000Z"),
        at(assistant("A unit."), "2026-12-27T00:00:04.000Z"),
    ]);
    assert_eq!(answers(&transcripts), ["A unit."]);
}

#[test]
fn orders_exchanges_by_the_time_they_were_asked() {
    let mut transcripts = Transcripts::new();
    transcripts.session("session-a", &[at(typed("later?"), "2026-12-26T12:00:00.000Z")]);
    transcripts.session("session-b", &[at(typed("sooner?"), "2026-12-26T09:00:00.000Z")]);
    assert_eq!(transcripts.questions(), ["sooner?", "later?"]);
}

#[test]
fn counts_history_copied_into_a_forked_session_once() {
    let shared = with(typed("what is a?"), "uuid", json!("shared"));
    let mut transcripts = Transcripts::new();
    transcripts.session("session-a", std::slice::from_ref(&shared));
    transcripts.session("session-b", &[shared, typed("what is b?")]);
    let kept: Vec<_> = transcripts
        .exchanges()
        .into_iter()
        .map(|e| (e.session_id, e.question, e.position))
        .collect();
    assert_eq!(
        kept,
        [
            ("session-a".into(), "what is a?".into(), 0),
            ("session-b".into(), "what is b?".into(), 1)
        ]
    );
}
