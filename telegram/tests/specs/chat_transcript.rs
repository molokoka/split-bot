use split_telegram::api::{InlineKeyboardButton, InlineKeyboardMarkup, InputRichMessage, RichBlockTableCell};

use crate::support::readable::readable_html;
use crate::support::{ChatEvent, bot_sent, button_label_on, newest_force_reply_prompt, render_chat, visible_buttons};

fn sent(message_id: i64, text: &str, keyboard: Option<InlineKeyboardMarkup>, is_force_reply: bool) -> ChatEvent {
    ChatEvent::BotSent {
        message_id,
        text: Some(text.into()),
        rich_message: None,
        keyboard,
        is_force_reply,
    }
}

fn sent_rich(message_id: i64, rich_message: InputRichMessage) -> ChatEvent {
    ChatEvent::BotSent {
        message_id,
        text: None,
        rich_message: Some(rich_message),
        keyboard: None,
        is_force_reply: false,
    }
}

fn edited(message_id: i64, text: &str, keyboard: Option<InlineKeyboardMarkup>) -> ChatEvent {
    ChatEvent::BotEdited {
        message_id,
        text: Some(text.into()),
        rich_message: None,
        keyboard,
    }
}

fn keyboard(rows: Vec<Vec<(&str, &str)>>) -> InlineKeyboardMarkup {
    InlineKeyboardMarkup {
        inline_keyboard: rows
            .into_iter()
            .map(|row| {
                row.into_iter()
                    .map(|(text, data)| InlineKeyboardButton::callback(text, data))
                    .collect()
            })
            .collect(),
    }
}

fn render(events: &[ChatEvent]) -> String {
    render_chat(events, None)
}

#[test]
fn renders_a_bot_message_with_its_message_id() {
    assert_eq!(render(&[bot_sent(1, "Split cancelled.")]), "#1 bot: Split cancelled.");
}

#[test]
fn marks_a_force_reply_prompt_since_thats_what_makes_it_answerable() {
    assert_eq!(
        render(&[sent(3, "How much is @alice's share?", None, true)]),
        "#3 bot (force reply): How much is @alice's share?"
    );
}

#[test]
fn renders_a_keyboard_as_bracketed_labels_one_line_per_row() {
    let events = [sent(
        2,
        "Entered 0.00 USD of 90.00 USD",
        Some(keyboard(vec![
            vec![("Cancel", "split:cancel"), ("Confirm", "split:confirm")],
            vec![("Something else", "split:other")],
        ])),
        false,
    )];

    assert_eq!(
        render(&events),
        "#2 bot: Entered 0.00 USD of 90.00 USD\n     [Cancel] [Confirm]\n     [Something else]"
    );
}

#[test]
fn shows_an_edited_messages_latest_text_in_its_original_position_like_a_real_chat_does() {
    let events = [
        bot_sent(1, "first"),
        bot_sent(2, "second"),
        edited(1, "first, edited", None),
    ];

    assert_eq!(render(&events), "#1 bot: first, edited\n#2 bot: second");
}

#[test]
fn drops_a_deleted_message_entirely() {
    let events = [
        bot_sent(1, "still here"),
        bot_sent(2, "gone"),
        ChatEvent::BotDeleted { message_id: 2 },
        bot_sent(3, "after"),
    ];

    assert_eq!(render(&events), "#1 bot: still here\n#3 bot: after");
}

#[test]
fn renders_a_rich_table_with_columns_wide_enough_for_every_cell() {
    let table = InputRichMessage::table(
        vec![
            vec![
                RichBlockTableCell::header("Person"),
                RichBlockTableCell::header("Amount"),
            ],
            vec![RichBlockTableCell::new("@alice"), RichBlockTableCell::new("50.00 USD")],
            vec![RichBlockTableCell::new("@bobby"), RichBlockTableCell::new("—")],
        ],
        None,
    );

    assert_eq!(
        render(&[sent_rich(1, table)]),
        "#1 bot:\n     | Person | Amount    |\n     | @alice | 50.00 USD |\n     | @bobby | —         |"
    );
}

#[test]
fn spreads_a_multiline_cell_over_continuation_lines_within_its_own_row() {
    let table = InputRichMessage::table(
        vec![
            vec![
                RichBlockTableCell::header("Split"),
                RichBlockTableCell::header("Status"),
            ],
            vec![
                RichBlockTableCell::new("dinner\n90.00 USD"),
                RichBlockTableCell::new("@alice 50.00 USD\n@bobby —"),
            ],
        ],
        None,
    );

    assert_eq!(
        render(&[sent_rich(1, table)]),
        "#1 bot:\n     | Split     | Status           |\n     | dinner    | @alice 50.00 USD |\n     | 90.00 USD | @bobby —         |"
    );
}

#[test]
fn renders_a_paragraph_block_as_plain_text() {
    assert_eq!(
        render(&[sent_rich(1, InputRichMessage::paragraph("No pending splits."))]),
        "#1 bot:\n     No pending splits."
    );
}

#[test]
fn renders_an_html_message_as_its_source() {
    assert_eq!(
        render(&[sent_rich(1, InputRichMessage::html("<p>Q</p>\n<p>A</p>"))]),
        "#1 bot:\n     <p>Q</p>\n     <p>A</p>"
    );
}

#[test]
fn the_readable_view_shows_an_html_message_the_way_the_chat_does() {
    for (html, shown) in [
        (
            "<h3>lock file — kept</h3>\n<p>Pins <b>exact</b> versions.</p>",
            vec!["# lock file — kept", "Pins exact versions."],
        ),
        ("<p><i>npm ci<br>pnpm install</i></p>", vec!["npm ci", "pnpm install"]),
        (
            "<p><tg-spoiler>type: alias<br>interface: shape</tg-spoiler></p>",
            vec!["(hidden: type: alias", "interface: shape)"],
        ),
        ("<p>&lt;b&gt; &amp;amp; &amp;lt;</p>", vec!["<b> &amp; &lt;"]),
        (
            "<h3>zod</h3>\n<table bordered striped><tr><th>Term</th><th>Usage</th></tr>\n\
             <tr><td>a &lt; b</td><td align=\"right\">12</td></tr></table>\n<p>After.</p>",
            vec!["# zod", "| Term  | Usage |", "| a < b | 12    |", "After."],
        ),
    ] {
        assert_eq!(readable_html(html), shown, "{html}");
    }
}

#[test]
#[should_panic(expected = "the readable view knows no such tag")]
fn the_readable_view_refuses_a_tag_it_does_not_know() {
    readable_html("<p><u>lock file</u></p>");
}

#[test]
fn indents_the_continuation_lines_of_a_multiline_bot_message() {
    assert_eq!(
        render(&[bot_sent(1, "dinner — 90.00 USD\npaid by @alice")]),
        "#1 bot: dinner — 90.00 USD\n     paid by @alice"
    );
}

#[test]
fn leaves_a_blank_line_in_a_message_blank_rather_than_padding_it_with_the_indent() {
    assert_eq!(
        render(&[bot_sent(1, "Expense added:\n\n@alice paid 90.00 USD")]),
        "#1 bot: Expense added:\n\n     @alice paid 90.00 USD"
    );
}

#[test]
fn renders_what_each_person_did_commands_replies_and_taps() {
    let events = [
        ChatEvent::UserSent {
            actor: "alice".into(),
            text: "/split 90 dinner @bobby".into(),
            reply_to_message_id: None,
        },
        sent(1, "How much is @alice's share?", None, true),
        ChatEvent::UserSent {
            actor: "alice".into(),
            text: "50".into(),
            reply_to_message_id: Some(1),
        },
        ChatEvent::UserTapped {
            actor: "bobby".into(),
            button_label: "Confirm".into(),
            message_id: 2,
        },
    ];

    assert_eq!(
        render(&events),
        "[alice] /split 90 dinner @bobby\n#1 bot (force reply): How much is @alice's share?\n[alice] ↳#1 50\n[bobby] taps [Confirm] on #2"
    );
}

#[test]
fn renders_a_callback_alert_naming_who_saw_it() {
    assert_eq!(
        render(&[ChatEvent::BotAlerted {
            actor: Some("bobby".into()),
            text: "You're not part of this split.".into()
        }]),
        r#"(alert to bobby: "You're not part of this split.")"#
    );
}

#[test]
fn renders_an_alert_with_no_known_actor() {
    assert_eq!(
        render(&[ChatEvent::BotAlerted {
            actor: None,
            text: "This split is no longer active.".into()
        }]),
        r#"(alert: "This split is no longer active.")"#
    );
}

#[test]
fn tail_keeps_only_the_last_n_entries_so_a_focused_test_can_pin_just_its_own_slice() {
    let events = [bot_sent(1, "one"), bot_sent(2, "two"), bot_sent(3, "three")];

    assert_eq!(render_chat(&events, Some(2)), "#2 bot: two\n#3 bot: three");
}

#[test]
fn counts_a_multi_line_message_as_one_entry_for_tail_purposes() {
    let events = [
        bot_sent(1, "one"),
        sent(2, "two", Some(keyboard(vec![vec![("Cancel", "split:cancel")]])), false),
    ];

    assert_eq!(render_chat(&events, Some(1)), "#2 bot: two\n     [Cancel]");
}

#[test]
fn finds_the_visible_buttons_carrying_a_label_so_a_test_can_tap_what_it_can_see() {
    let cancel = keyboard(vec![vec![("Cancel", "split:cancel")]]);
    let events = [
        sent(1, "coffee actions", Some(cancel.clone()), false),
        sent(2, "dinner actions", Some(cancel), false),
    ];

    assert_eq!(
        visible_buttons(&events, "Cancel"),
        vec![(1, "split:cancel".to_string()), (2, "split:cancel".to_string())]
    );
    assert!(visible_buttons(&events, "Confirm").is_empty());
}

#[test]
fn forgets_the_buttons_of_a_deleted_message() {
    let events = [
        sent(
            1,
            "actions",
            Some(keyboard(vec![vec![("Cancel", "split:cancel")]])),
            false,
        ),
        ChatEvent::BotDeleted { message_id: 1 },
    ];

    assert!(visible_buttons(&events, "Cancel").is_empty());
}

#[test]
fn takes_the_buttons_from_a_messages_latest_edit_not_the_keyboard_it_was_sent_with() {
    let events = [
        sent(
            1,
            "actions",
            Some(keyboard(vec![vec![("Cancel", "split:cancel")]])),
            false,
        ),
        edited(
            1,
            "actions",
            Some(keyboard(vec![vec![
                ("Cancel", "split:cancel"),
                ("Confirm", "split:confirm"),
            ]])),
        ),
    ];

    assert_eq!(
        visible_buttons(&events, "Confirm"),
        vec![(1, "split:confirm".to_string())]
    );
}

#[test]
fn labels_a_button_from_the_message_it_is_on() {
    let events = [sent(
        4,
        "actions",
        Some(keyboard(vec![vec![("Confirm", "split:confirm")]])),
        false,
    )];

    assert_eq!(
        button_label_on(&events, 4, "split:confirm"),
        Some("Confirm".to_string())
    );
    assert_eq!(button_label_on(&events, 4, "split:cancel"), None);
}

#[test]
fn points_at_the_newest_force_reply_prompt_ignoring_plain_messages_and_deleted_prompts() {
    let mut events = vec![
        sent(1, "alice's share?", None, true),
        bot_sent(2, "not a prompt"),
        sent(3, "bobby's share?", None, true),
    ];

    assert_eq!(newest_force_reply_prompt(&events), Some(3));
    events.push(ChatEvent::BotDeleted { message_id: 3 });
    assert_eq!(newest_force_reply_prompt(&events), Some(1));
    assert_eq!(newest_force_reply_prompt(&[]), None);
}

#[test]
fn renders_an_empty_chat_as_an_empty_string() {
    assert_eq!(render(&[]), "");
}
