mod common;

use common::{Transcripts, typed, user, with};
use serde_json::json;

fn kept(text: &str) -> Vec<String> {
    Transcripts::of(&[typed(text)]).questions()
}

#[test]
fn keeps_a_message_with_a_question_mark() {
    assert_eq!(kept("is the cache shared ?"), ["is the cache shared ?"]);
}

#[test]
fn keeps_an_asking_phrase_without_a_question_mark() {
    for text in [
        "ok what is a lock file",
        "What's a monad",
        "what are generics",
        "what does npm ci do",
        "why are there two manifests",
        "explain hoisting",
        "how does tree shaking work",
        "how do i pin a version",
        "the difference between type and interface",
        "I don't get it",
        "i dont get it",
        "I don’t get it",
    ] {
        assert_eq!(kept(text), [text]);
    }
}

#[test]
fn drops_a_message_that_does_not_ask() {
    assert!(kept("add a lock file to the repo").is_empty());
}

#[test]
fn does_not_find_an_asking_phrase_inside_a_longer_word() {
    assert!(kept("rename whyever to explained").is_empty());
}

#[test]
fn does_not_take_the_query_of_a_url_for_a_question() {
    assert!(kept("open https://example.com/list?page=2 please").is_empty());
}

#[test]
fn keeps_a_question_that_ends_in_a_url() {
    let text = "have you seen https://example.com/list?page=2?";
    assert_eq!(kept(text), [text]);
}

#[test]
fn keeps_an_accepted_suggestion_and_a_queued_prompt() {
    let transcripts = Transcripts::of(&[
        with(
            user(json!("what is hoisting")),
            "promptSource",
            json!("suggestion_accepted"),
        ),
        with(user(json!("what is linking")), "promptSource", json!("queued")),
    ]);
    assert_eq!(transcripts.questions(), ["what is hoisting", "what is linking"]);
}

#[test]
fn keeps_a_question_queued_while_the_assistant_was_working() {
    let transcripts = Transcripts::of(&[common::queued_mid_turn("what is hoisting")]);
    assert_eq!(transcripts.questions(), ["what is hoisting"]);
}

#[test]
fn drops_a_notification_queued_while_the_assistant_was_working() {
    let mut line = common::queued_mid_turn("why did the task stop?");
    line["attachment"].as_object_mut().unwrap().remove("humanTurn");
    assert!(Transcripts::of(&[line]).questions().is_empty());
}

#[test]
fn drops_prompts_that_came_from_the_system_or_a_script() {
    let transcripts = Transcripts::of(&[
        with(user(json!("why did the task stop?")), "promptSource", json!("system")),
        with(user(json!("what is in this file?")), "promptSource", json!("sdk")),
        user(json!("This session is being continued. Why?")),
    ]);
    assert!(transcripts.questions().is_empty());
}

#[test]
fn drops_sidechain_lines() {
    assert!(
        Transcripts::of(&[with(typed("what is a crate?"), "isSidechain", json!(true))])
            .questions()
            .is_empty()
    );
}

#[test]
fn drops_meta_lines() {
    assert!(
        Transcripts::of(&[with(typed("what is a crate?"), "isMeta", json!(true))])
            .questions()
            .is_empty()
    );
}

#[test]
fn drops_tool_results() {
    let content = json!([{ "type": "tool_result", "tool_use_id": "t1", "content": "what is this?" }]);
    assert!(Transcripts::of(&[user(content)]).questions().is_empty());
}

#[test]
fn drops_slash_commands_and_their_output() {
    let transcripts = Transcripts::of(&[
        typed("<command-name>/ask</command-name>\n<command-args>what is a crate?</command-args>"),
        typed("<command-message>ask</command-message>\n<command-name>/ask</command-name>\nwhy?"),
        typed("<local-command-stdout>what is new?</local-command-stdout>"),
        typed("<bash-input>what is this?</bash-input>"),
        typed("<bash-stdout>why?</bash-stdout>"),
        typed("/flow:ask what is a crate?"),
    ]);
    assert!(transcripts.questions().is_empty());
}

#[test]
fn keeps_a_question_that_starts_with_a_path() {
    assert_eq!(kept("/etc/hosts what is it for?"), ["/etc/hosts what is it for?"]);
}

#[test]
fn reads_the_text_blocks_of_a_message_with_an_image() {
    let content = json!([{ "type": "text", "text": "what is this icon?" }, { "type": "image", "source": {} }]);
    let transcripts = Transcripts::of(&[with(user(content), "promptSource", json!("typed"))]);
    assert_eq!(transcripts.questions(), ["what is this icon?"]);
}

#[test]
fn cuts_pasted_content_out_of_a_question() {
    assert_eq!(
        kept("what is a shim?\n<pasted_content id=\"a1\">\nwhy </pasted_content> not?\n</pasted_content id=\"a1\">\n"),
        ["what is a shim?"]
    );
}

#[test]
fn drops_a_message_whose_only_question_is_pasted() {
    assert!(kept("reply to this <pasted_content>are you free?</pasted_content>").is_empty());
}

#[test]
fn cuts_system_reminders_out_of_a_question() {
    assert_eq!(
        kept("<system-reminder>why?</system-reminder>what is a shim?"),
        ["what is a shim?"]
    );
}

#[test]
fn keeps_a_question_about_the_tag_itself() {
    assert_eq!(kept("what is <pasted_content> for?"), ["what is <pasted_content> for?"]);
}

#[test]
fn drops_editor_review_comments() {
    assert!(kept("Code review comments from my editor:\n\n 1. main.rs:4\n Comment: why is this here?").is_empty());
}

#[test]
fn drops_a_question_longer_than_1500_characters() {
    let longest = format!("why {}", "é".repeat(1_496));
    assert_eq!(kept(&longest), std::slice::from_ref(&longest));
    assert!(kept(&format!("{longest}é")).is_empty());
}

#[test]
fn measures_a_question_without_its_pasted_content() {
    let text = format!("what is this? <pasted_content>{}</pasted_content>", "x".repeat(2_000));
    assert_eq!(kept(&text), ["what is this?"]);
}
