use split_telegram::api::{
    BotCommand, InlineKeyboardButton, InlineKeyboardMarkup, InputRichMessage, RichBlockTableCell, TelegramApi, TgChat,
    TgChatMember, TgMessage, TgUpdate, TgUser,
};
use split_telegram::http_api::HttpTelegramApi;

use crate::support::http_server::MockTelegram;

fn api(token: &str, server: &MockTelegram) -> HttpTelegramApi {
    HttpTelegramApi::new(token, &server.base_url)
}

#[test]
fn get_updates_parses_the_response_and_requests_the_right_path() {
    let server = MockTelegram::returning(
        r#"{"ok":true,"result":[{"update_id":1,"message":{"message_id":10,
        "from":{"id":99,"first_name":"Alice","username":"alice"},
        "chat":{"id":-100,"type":"group"},"text":"/help"}}]}"#,
    );

    let updates = api("test-token", &server).get_updates(None, 0).unwrap();

    assert_eq!(
        updates,
        vec![TgUpdate {
            update_id: 1,
            message: Some(TgMessage {
                message_id: 10,
                from: Some(TgUser {
                    id: 99,
                    first_name: "Alice".into(),
                    username: Some("alice".into())
                }),
                chat: TgChat {
                    id: -100,
                    chat_type: "group".into()
                },
                text: Some("/help".into()),
                reply_to_message: None,
            }),
            callback_query: None,
            my_chat_member: None,
        }]
    );
    let request = server.single_request();
    assert_eq!(
        (request.method.as_str(), request.path.as_str()),
        ("GET", "/bottest-token/getUpdates?timeout=0")
    );
}

#[test]
fn get_updates_includes_the_offset_when_given() {
    let server = MockTelegram::returning(r#"{"ok":true,"result":[]}"#);

    api("tok", &server).get_updates(Some(42), 5).unwrap();

    assert_eq!(server.single_request().path, "/bottok/getUpdates?timeout=5&offset=42");
}

#[test]
fn get_updates_treats_a_failed_response_without_a_result_as_no_updates() {
    let server = MockTelegram::returning(r#"{"ok":false,"error_code":409,"description":"Conflict"}"#);

    assert_eq!(api("tok", &server).get_updates(None, 0).unwrap(), vec![]);
}

#[test]
fn send_message_posts_chat_id_and_text_as_json_and_returns_the_sent_message_id() {
    let server = MockTelegram::returning(r#"{"ok":true,"result":{"message_id":55,"chat":{"id":-100,"type":"group"}}}"#);

    let message_id = api("tok", &server).send_message(-100, "hi", None).unwrap();

    let request = server.single_request();
    assert_eq!(
        (request.method.as_str(), request.path.as_str()),
        ("POST", "/bottok/sendMessage")
    );
    assert_eq!(request.body, r#"{"chat_id":-100,"text":"hi","parse_mode":"HTML"}"#);
    assert_eq!(message_id, 55);
}

#[test]
fn send_message_fails_when_telegram_rejects_it() {
    let server = MockTelegram::returning(r#"{"ok":false,"error_code":400,"description":"Bad Request"}"#);

    assert!(api("tok", &server).send_message(-100, "<b", None).is_err());
}

fn failed_sends(token: &str, base_url: &str) -> [String; 2] {
    let api = HttpTelegramApi::new(token, base_url);
    [
        api.send_message(-100, "hi", None),
        api.send_rich_message(-100, &InputRichMessage::html("<p>hi</p>"), None),
    ]
    .map(|it| it.unwrap_err().to_string())
}

#[test]
fn a_refused_send_says_why() {
    for (status, reply, expected) in [
        (
            "400 Bad Request",
            r#"{"ok":false,"error_code":400,"description":"Bad Request: can't parse entities"}"#,
            "400 Bad Request: can't parse entities",
        ),
        (
            "429 Too Many Requests",
            r#"{"ok":false,"error_code":429,"description":"Too Many Requests: retry after 5","parameters":{"retry_after":5}}"#,
            "429 Too Many Requests: retry after 5",
        ),
        (
            "200 OK",
            r#"{"ok":false,"description":"Something broke"}"#,
            "no code Something broke",
        ),
        (
            "500 Internal Server Error",
            r#"{"ok":false,"error_code":500}"#,
            "500 no reason given",
        ),
    ] {
        let server = MockTelegram::returning_status(status, reply);

        assert_eq!(failed_sends("tok", &server.base_url), [expected; 2], "{reply}");
    }
}

#[test]
fn a_refused_send_never_shows_the_token() {
    let token = "123:secret";
    for reply in [
        r#"{"ok":false,"error_code":400,"description":"Bad Request"}"#,
        r#"{"ok":false}"#,
        r#"{"ok":true}"#,
        "<html>502 Bad Gateway</html>",
        "",
    ] {
        let server = MockTelegram::returning(reply);

        for error in failed_sends(token, &server.base_url) {
            assert!(!error.contains(token), "{reply}: {error}");
        }
    }
    for base_url in ["http://127.0.0.1:1", "nonsense", "http://bad host"] {
        for error in failed_sends(token, base_url) {
            assert!(!error.contains(token), "{base_url}: {error}");
        }
    }
}

#[test]
fn send_message_includes_reply_markup_when_a_keyboard_is_given() {
    let server = MockTelegram::returning(r#"{"ok":true,"result":{"message_id":1,"chat":{"id":-100,"type":"group"}}}"#);
    let keyboard = InlineKeyboardMarkup {
        inline_keyboard: vec![vec![InlineKeyboardButton::callback("Equal", "split:mode:equal")]],
    };

    api("tok", &server)
        .send_message(-100, "How should this be split?", Some(&keyboard))
        .unwrap();

    assert_eq!(
        server.single_request().body,
        r#"{"chat_id":-100,"text":"How should this be split?","parse_mode":"HTML","reply_markup":{"inline_keyboard":[[{"text":"Equal","callback_data":"split:mode:equal"}]]}}"#
    );
}

#[test]
fn send_rich_message_posts_chat_id_and_rich_message_as_json_and_returns_the_sent_message_id() {
    let server = MockTelegram::returning(r#"{"ok":true,"result":{"message_id":56,"chat":{"id":-100,"type":"group"}}}"#);
    let message = InputRichMessage::table(
        vec![
            vec![RichBlockTableCell::header("ID")],
            vec![RichBlockTableCell::new("e1")],
        ],
        Some("Last 10 expenses"),
    );

    let message_id = api("tok", &server).send_rich_message(-100, &message, None).unwrap();

    let request = server.single_request();
    assert_eq!(request.path, "/bottok/sendRichMessage");
    assert_eq!(
        request.body,
        r#"{"chat_id":-100,"rich_message":{"blocks":[{"type":"table","cells":[[{"text":"ID","is_header":true}],[{"text":"e1"}]],"caption":"Last 10 expenses"}]}}"#
    );
    assert_eq!(message_id, 56);
}

#[test]
fn edit_message_text_posts_chat_id_message_id_text_and_an_optional_keyboard() {
    let server = MockTelegram::returning(r#"{"ok":true}"#);
    let keyboard = InlineKeyboardMarkup {
        inline_keyboard: vec![vec![InlineKeyboardButton::callback("Confirm", "split:confirm")]],
    };

    api("tok", &server)
        .edit_message_text(-100, 42, "Split cancelled.", Some(&keyboard))
        .unwrap();

    let request = server.single_request();
    assert_eq!(request.path, "/bottok/editMessageText");
    assert_eq!(
        request.body,
        r#"{"chat_id":-100,"message_id":42,"text":"Split cancelled.","parse_mode":"HTML","reply_markup":{"inline_keyboard":[[{"text":"Confirm","callback_data":"split:confirm"}]]}}"#
    );
}

#[test]
fn edit_message_text_ignores_what_telegram_answers() {
    let server = MockTelegram::returning(r#"{"ok":false,"description":"Bad Request: message is not modified"}"#);

    assert!(api("tok", &server).edit_message_text(-100, 42, "same", None).is_ok());
}

#[test]
fn edit_rich_message_posts_chat_id_message_id_and_rich_message() {
    let server = MockTelegram::returning(r#"{"ok":true}"#);

    api("tok", &server)
        .edit_rich_message(-100, 42, &InputRichMessage::paragraph("Split cancelled."), None)
        .unwrap();

    let request = server.single_request();
    assert_eq!(
        request.body,
        r#"{"chat_id":-100,"message_id":42,"rich_message":{"blocks":[{"type":"paragraph","text":"Split cancelled."}]}}"#
    );
    assert_eq!(request.path, "/bottok/editMessageText");
}

#[test]
fn an_html_rich_message_is_sent_and_edited_with_html_as_its_only_content() {
    let server = MockTelegram::returning(r#"{"ok":true,"result":{"message_id":56,"chat":{"id":7,"type":"private"}}}"#);
    let message = InputRichMessage::html("<p>a &amp; b</p>");

    api("tok", &server).send_rich_message(7, &message, None).unwrap();

    assert_eq!(
        server.single_request().body,
        r#"{"chat_id":7,"rich_message":{"html":"<p>a &amp; b</p>"}}"#
    );

    let server = MockTelegram::returning(r#"{"ok":true}"#);
    let keyboard = InlineKeyboardMarkup {
        inline_keyboard: vec![vec![InlineKeyboardButton::callback("Keep", "keep:1")]],
    };

    api("tok", &server)
        .edit_rich_message(7, 56, &message, Some(&keyboard))
        .unwrap();

    let request = server.single_request();
    assert_eq!(request.path, "/bottok/editMessageText");
    assert_eq!(
        request.body,
        r#"{"chat_id":7,"message_id":56,"rich_message":{"html":"<p>a &amp; b</p>"},"reply_markup":{"inline_keyboard":[[{"text":"Keep","callback_data":"keep:1"}]]}}"#
    );
}

#[test]
fn send_force_reply_prompt_posts_chat_id_text_and_a_force_reply_reply_markup_returning_the_sent_message_id() {
    let server = MockTelegram::returning(r#"{"ok":true,"result":{"message_id":57,"chat":{"id":-100,"type":"group"}}}"#);

    let message_id = api("tok", &server)
        .send_force_reply_prompt(-100, "How much is @bob's share?")
        .unwrap();

    let request = server.single_request();
    assert_eq!(request.path, "/bottok/sendMessage");
    assert_eq!(
        request.body,
        r#"{"chat_id":-100,"text":"How much is @bob's share?","parse_mode":"HTML","reply_markup":{"force_reply":true}}"#
    );
    assert_eq!(message_id, 57);
}

#[test]
fn delete_message_posts_chat_id_and_message_id() {
    let server = MockTelegram::returning(r#"{"ok":true}"#);

    api("tok", &server).delete_message(-100, 42).unwrap();

    let request = server.single_request();
    assert_eq!(request.path, "/bottok/deleteMessage");
    assert_eq!(request.body, r#"{"chat_id":-100,"message_id":42}"#);
}

#[test]
fn answer_callback_query_posts_callback_query_id_text_and_show_alert() {
    let server = MockTelegram::returning(r#"{"ok":true}"#);

    api("tok", &server)
        .answer_callback_query("cbq1", Some("Only the invoker can do that."), true)
        .unwrap();

    let request = server.single_request();
    assert_eq!(request.path, "/bottok/answerCallbackQuery");
    assert_eq!(
        request.body,
        r#"{"callback_query_id":"cbq1","text":"Only the invoker can do that.","show_alert":true}"#
    );
}

#[test]
fn answer_callback_query_omits_text_and_show_alert_when_not_given() {
    let server = MockTelegram::returning(r#"{"ok":true}"#);

    api("tok", &server).answer_callback_query("cbq1", None, false).unwrap();

    assert_eq!(server.single_request().body, r#"{"callback_query_id":"cbq1"}"#);
}

#[test]
fn get_chat_administrators_parses_the_response() {
    let server =
        MockTelegram::returning(r#"{"ok":true,"result":[{"status":"creator","user":{"id":7,"first_name":"Owner"}}]}"#);

    let admins = api("tok", &server).get_chat_administrators(-100).unwrap();

    assert_eq!(
        admins,
        vec![TgChatMember {
            status: "creator".into(),
            user: TgUser {
                id: 7,
                first_name: "Owner".into(),
                username: None
            }
        }]
    );
    assert_eq!(
        server.single_request().path,
        "/bottok/getChatAdministrators?chat_id=-100"
    );
}

#[test]
fn set_my_commands_posts_the_command_list_as_json() {
    let server = MockTelegram::returning(r#"{"ok":true}"#);

    api("tok", &server)
        .set_my_commands(&[BotCommand::new("start", "Start using the bot")])
        .unwrap();

    let request = server.single_request();
    assert_eq!(request.path, "/bottok/setMyCommands");
    assert_eq!(
        request.body,
        r#"{"commands":[{"command":"start","description":"Start using the bot"}]}"#
    );
}

#[test]
fn a_call_fails_when_telegram_cant_be_reached() {
    let unreachable = HttpTelegramApi::new("tok", "http://127.0.0.1:1");

    assert!(unreachable.set_my_commands(&[]).is_err());
}
