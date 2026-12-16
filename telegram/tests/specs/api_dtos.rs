use split_telegram::api::{
    GetChatAdministratorsResponse, GetUpdatesResponse, InlineKeyboardButton, TgCallbackQuery, TgChat, TgChatMember,
    TgChatMemberUpdated, TgMessage, TgUpdate, TgUser,
};

fn user(id: i64, first_name: &str, username: Option<&str>) -> TgUser {
    TgUser {
        id,
        first_name: first_name.into(),
        username: username.map(str::to_string),
    }
}

fn chat(id: i64, chat_type: &str) -> TgChat {
    TgChat {
        id,
        chat_type: chat_type.into(),
    }
}

fn message(message_id: i64, chat: TgChat) -> TgMessage {
    TgMessage {
        message_id,
        from: None,
        chat,
        text: None,
        reply_to_message: None,
    }
}

fn update(update_id: i64) -> TgUpdate {
    TgUpdate {
        update_id,
        message: None,
        callback_query: None,
        my_chat_member: None,
    }
}

#[test]
fn deserializes_a_get_updates_response_with_a_text_message() {
    let body = r#"
        {
          "ok": true,
          "result": [
            {
              "update_id": 123456,
              "message": {
                "message_id": 42,
                "from": {"id": 987654321, "first_name": "Alice", "username": "alice_w"},
                "chat": {"id": -1001234567890, "type": "supergroup"},
                "text": "/add 90 dinner @bob"
              }
            }
          ]
        }"#;

    let parsed: GetUpdatesResponse = serde_json::from_str(body).unwrap();

    let mut expected = update(123456);
    expected.message = Some(TgMessage {
        from: Some(user(987654321, "Alice", Some("alice_w"))),
        text: Some("/add 90 dinner @bob".into()),
        ..message(42, chat(-1001234567890, "supergroup"))
    });
    assert_eq!(
        parsed,
        GetUpdatesResponse {
            ok: true,
            result: vec![expected]
        }
    );
}

#[test]
fn deserializes_a_get_chat_administrators_response() {
    let body = r#"{"ok": true, "result": [{"status": "administrator", "user": {"id": 111, "first_name": "Bob"}}]}"#;

    let parsed: GetChatAdministratorsResponse = serde_json::from_str(body).unwrap();

    assert_eq!(
        parsed,
        GetChatAdministratorsResponse {
            ok: true,
            result: vec![TgChatMember {
                status: "administrator".into(),
                user: user(111, "Bob", None)
            }],
        }
    );
}

#[test]
fn a_message_with_no_sender_or_text_deserializes_with_nones() {
    let body = r#"{"update_id": 1, "message": {"message_id": 1, "chat": {"id": 5, "type": "private"}}}"#;

    let parsed: TgUpdate = serde_json::from_str(body).unwrap();

    assert_eq!(
        parsed,
        TgUpdate {
            message: Some(message(1, chat(5, "private"))),
            ..update(1)
        }
    );
}

#[test]
fn deserializes_an_update_with_a_callback_query() {
    let body = r#"
        {
          "update_id": 5,
          "callback_query": {
            "id": "cbq1",
            "from": {"id": 1, "first_name": "Alice", "username": "alice_w"},
            "message": {
              "message_id": 42,
              "chat": {"id": -100, "type": "group"}
            },
            "data": "split:mode:exact"
          }
        }"#;

    let parsed: TgUpdate = serde_json::from_str(body).unwrap();

    assert_eq!(
        parsed,
        TgUpdate {
            callback_query: Some(TgCallbackQuery {
                id: "cbq1".into(),
                from: user(1, "Alice", Some("alice_w")),
                message: Some(message(42, chat(-100, "group"))),
                data: Some("split:mode:exact".into()),
            }),
            ..update(5)
        }
    );
}

#[test]
fn deserializes_an_update_where_the_bots_own_membership_in_a_group_changed() {
    let body = r#"
        {
          "update_id": 9,
          "my_chat_member": {
            "chat": {"id": -200, "type": "supergroup"},
            "old_chat_member": {"status": "left", "user": {"id": 42, "first_name": "SplitBot"}},
            "new_chat_member": {"status": "member", "user": {"id": 42, "first_name": "SplitBot"}}
          }
        }"#;

    let parsed: TgUpdate = serde_json::from_str(body).unwrap();

    let split_bot = user(42, "SplitBot", None);
    assert_eq!(
        parsed,
        TgUpdate {
            my_chat_member: Some(TgChatMemberUpdated {
                chat: chat(-200, "supergroup"),
                old_chat_member: TgChatMember {
                    status: "left".into(),
                    user: split_bot.clone()
                },
                new_chat_member: TgChatMember {
                    status: "member".into(),
                    user: split_bot
                },
            }),
            ..update(9)
        }
    );
}

#[test]
fn an_inline_keyboard_button_can_carry_a_url_instead_of_callback_data() {
    let encoded = serde_json::to_string(&InlineKeyboardButton::url(
        "Add me to a group",
        "https://t.me/split_bot?startgroup=split",
    ))
    .unwrap();

    assert_eq!(
        encoded,
        r#"{"text":"Add me to a group","url":"https://t.me/split_bot?startgroup=split"}"#
    );
}

#[test]
fn deserializes_a_message_thats_a_reply_to_another_message() {
    let body = r#"
        {
          "message_id": 7,
          "from": {"id": 1, "first_name": "Alice"},
          "chat": {"id": -100, "type": "group"},
          "text": "50",
          "reply_to_message": {
            "message_id": 3,
            "chat": {"id": -100, "type": "group"}
          }
        }"#;

    let parsed: TgMessage = serde_json::from_str(body).unwrap();

    assert_eq!(
        parsed,
        TgMessage {
            from: Some(user(1, "Alice", None)),
            text: Some("50".into()),
            reply_to_message: Some(Box::new(message(3, chat(-100, "group")))),
            ..message(7, chat(-100, "group"))
        }
    );
}

#[test]
fn ignores_fields_the_bot_doesnt_read() {
    let body = r#"{"update_id": 1, "edited_message": {"x": 1}, "message": {"message_id": 1, "date": 5, "chat": {"id": 5, "type": "private", "title": "t"}}}"#;

    let parsed: TgUpdate = serde_json::from_str(body).unwrap();

    assert_eq!(parsed.message.map(|it| it.message_id), Some(1));
}
