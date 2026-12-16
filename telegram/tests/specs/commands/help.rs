use std::rc::Rc;

use split_core::{GroupId, MemberId};
use split_telegram::api::{InlineKeyboardButton, InlineKeyboardMarkup};
use split_telegram::commands::{COMMANDS_CALLBACK_DATA, HELP_TEXT, HelpCommand, StartCommand};
use split_telegram::router::{CommandContext, GroupJoinContext};

use crate::support::{FakeTelegramApi, World};

const GROUP_JOIN_TEXT: &str = "👋 Hi! I split expenses for this group.\n\nOne thing first: everyone who'll be <code>@mentioned</code> in /split needs to send me /start — type /start here to register yourself.\n\nThis group's default currency is USD — change it anytime with /currency.\n\nTap below to see everything I can do.";

fn context(member_id: &MemberId, group_id: &GroupId) -> CommandContext {
    CommandContext {
        chat_id: -1,
        member_id: member_id.clone(),
        external_user_id: "1".into(),
        group_id: group_id.clone(),
        args: String::new(),
    }
}

fn start(w: &World) -> StartCommand {
    StartCommand::new(
        w.group_repository.clone(),
        w.member_repository.clone(),
        w.platform_directory.clone(),
        w.api.clone(),
    )
}

#[test]
fn help_command_sends_the_help_text() {
    let api = Rc::new(FakeTelegramApi::default());

    HelpCommand::new(api.clone())
        .handle(&context(&MemberId::new("m1"), &GroupId::new("g1")))
        .unwrap();

    assert_eq!(api.sent_messages(), vec![(-1, HELP_TEXT.to_string())]);
}

#[test]
fn the_help_text_lists_every_command_with_html_safe_placeholders() {
    assert_eq!(
        HELP_TEXT,
        "🎯 Essential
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

To mention someone in <code>/split</code> or <code>/settle</code>, they need to have sent me /start at least once."
    );
}

#[test]
fn start_command_nudges_to_get_others_registered_when_the_caller_isnt_a_resolved_member() {
    let w = World::new();
    let group = w.group("-100001");

    start(&w).handle(&context(&MemberId::new("m1"), &group)).unwrap();

    assert_eq!(
        w.api.sent_messages(),
        vec![(
            -1,
            "✅ You're registered. Nobody else in the group has registered yet — ask everyone to run /start too."
                .to_string()
        )]
    );
    assert_eq!(w.api.sent_keyboards(), vec![None]);
}

#[test]
fn start_command_greets_the_caller_by_their_own_username_when_nudging_to_get_others_registered() {
    let w = World::new();
    let alice = w.member("1", Some("alice"), "Alice");
    let group = w.group("-100001");
    w.joined(&group, std::slice::from_ref(&alice));

    start(&w).handle(&context(&alice, &group)).unwrap();

    assert_eq!(
        w.api.sent_messages(),
        vec![(-1, "✅ You're registered, @alice. Nobody else in the group has registered yet — ask everyone to run /start too.".to_string())]
    );
}

#[test]
fn start_command_lists_who_else_is_already_registered_once_theres_more_than_just_the_caller() {
    let w = World::new();
    let alice = w.member("1", Some("alice"), "Alice");
    let bob = w.member("2", Some("bob"), "Bob");
    let group = w.group("-100001");
    w.joined(&group, &[alice.clone(), bob.clone()]);

    start(&w).handle(&context(&bob, &group)).unwrap();

    assert_eq!(
        w.api.sent_messages(),
        vec![(
            -1,
            "✅ You're registered, @bob — I'll recognize you when you're <code>@mentioned</code> in /split.\n\nHere's who's registered already: @alice, @bob\n— /members to check out members.".to_string()
        )]
    );
}

#[test]
fn start_command_welcome_new_group_tells_the_group_to_start_rather_than_claiming_anyone_already_has() {
    let w = World::new();
    let group = w.group("-100002");

    start(&w)
        .welcome_new_group(&GroupJoinContext {
            chat_id: -2,
            group_id: group,
        })
        .unwrap();

    assert_eq!(w.api.sent_messages(), vec![(-2, GROUP_JOIN_TEXT.to_string())]);
    assert_eq!(
        w.api.sent_keyboards(),
        vec![Some(InlineKeyboardMarkup {
            inline_keyboard: vec![vec![InlineKeyboardButton::callback(
                "📋 Commands",
                COMMANDS_CALLBACK_DATA
            )]],
        })]
    );
}
