use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use split_core::{GroupId, MemberId};
use split_telegram::api::{TgCallbackQuery, TgChat, TgChatMember, TgChatMemberUpdated, TgMessage, TgUpdate, TgUser};
use split_telegram::router::{
    CallbackContext, CallbackHandler, CallbackRouting, CommandContext, CommandHandler, CommandRouter, DmCommandContext,
    DmCommandHandler, DmRouting, GroupJoinContext, ReplyContext, ReplyRouting,
};

use crate::support::FakeIdentityResolver;

const ALICE_TG_ID: i64 = 1;
const GROUP_CHAT_ID: i64 = -1;
const DM_CHAT_ID: i64 = 555;
const JOINED_GROUP_CHAT_ID: i64 = -900;

type Calls<T> = Rc<RefCell<Vec<T>>>;

fn calls<T>() -> Calls<T> {
    Rc::new(RefCell::new(Vec::new()))
}

fn recording_command(into: &Calls<CommandContext>) -> CommandHandler {
    let into = into.clone();
    Box::new(move |context| {
        into.borrow_mut().push(context.clone());
        Ok(())
    })
}

fn ignoring_command() -> CommandHandler {
    Box::new(|_| Ok(()))
}

fn recording_callback(into: &Calls<CallbackContext>) -> CallbackHandler {
    let into = into.clone();
    Box::new(move |context| {
        into.borrow_mut().push(context.clone());
        Ok(())
    })
}

fn recording_dm(into: &Calls<DmCommandContext>) -> DmCommandHandler {
    let into = into.clone();
    Box::new(move |context| {
        into.borrow_mut().push(context.clone());
        Ok(())
    })
}

fn recording_reply(into: &Calls<ReplyContext>) -> ReplyRouting {
    let into = into.clone();
    ReplyRouting {
        handler: Some(Box::new(move |context| {
            into.borrow_mut().push(context.clone());
            Ok(())
        })),
        ..ReplyRouting::default()
    }
}

fn tracking_everything(routing: ReplyRouting) -> ReplyRouting {
    ReplyRouting {
        is_tracked: Box::new(|_, _| Ok(true)),
        ..routing
    }
}

fn alice() -> TgUser {
    TgUser {
        id: ALICE_TG_ID,
        first_name: "Alice".into(),
        username: None,
    }
}

fn split_bot() -> TgUser {
    TgUser {
        id: 42,
        first_name: "SplitBot".into(),
        username: None,
    }
}

fn chat(id: i64, chat_type: &str) -> TgChat {
    TgChat {
        id,
        chat_type: chat_type.into(),
    }
}

fn message_update(message: TgMessage) -> TgUpdate {
    TgUpdate {
        update_id: 1,
        message: Some(message),
        callback_query: None,
        my_chat_member: None,
    }
}

fn text_in(chat: TgChat, text: &str) -> TgMessage {
    TgMessage {
        message_id: 1,
        from: Some(alice()),
        chat,
        text: Some(text.into()),
        reply_to_message: None,
    }
}

fn an_update(text: &str) -> TgUpdate {
    message_update(text_in(chat(GROUP_CHAT_ID, "group"), text))
}

fn a_dm(text: &str) -> TgUpdate {
    message_update(text_in(chat(DM_CHAT_ID, "private"), text))
}

fn a_reply_to_message_3(text: &str) -> TgUpdate {
    message_update(TgMessage {
        message_id: 7,
        reply_to_message: Some(Box::new(TgMessage {
            message_id: 3,
            from: None,
            chat: chat(GROUP_CHAT_ID, "group"),
            text: None,
            reply_to_message: None,
        })),
        ..text_in(chat(GROUP_CHAT_ID, "group"), text)
    })
}

fn a_tap(id: &str, message: Option<TgMessage>, data: Option<&str>) -> TgUpdate {
    TgUpdate {
        update_id: 1,
        message: None,
        callback_query: Some(TgCallbackQuery {
            id: id.into(),
            from: alice(),
            message,
            data: data.map(str::to_string),
        }),
        my_chat_member: None,
    }
}

fn message_42() -> TgMessage {
    TgMessage {
        message_id: 42,
        from: None,
        chat: chat(GROUP_CHAT_ID, "group"),
        text: None,
        reply_to_message: None,
    }
}

fn membership_change(chat: TgChat, old_status: &str, new_status: &str) -> TgUpdate {
    TgUpdate {
        update_id: 1,
        message: None,
        callback_query: None,
        my_chat_member: Some(TgChatMemberUpdated {
            chat,
            old_chat_member: TgChatMember {
                status: old_status.into(),
                user: split_bot(),
            },
            new_chat_member: TgChatMember {
                status: new_status.into(),
                user: split_bot(),
            },
        }),
    }
}

fn router(identity: &Rc<FakeIdentityResolver>, handlers: Vec<(&str, CommandHandler)>) -> CommandRouter {
    CommandRouter::new(
        identity.clone(),
        handlers
            .into_iter()
            .map(|(name, handler)| (name.to_string(), handler))
            .collect(),
    )
}

fn joins_into(identity: &Rc<FakeIdentityResolver>, into: &Calls<GroupJoinContext>) -> CommandRouter {
    let into = into.clone();
    router(identity, vec![]).with_group_join_handler(Box::new(move |context| {
        into.borrow_mut().push(context.clone());
        Ok(())
    }))
}

mod group_chat_commands {
    use super::*;

    #[test]
    fn triggers_a_recognized_commands_action_forwarding_the_remaining_text_as_arguments() {
        let identity = Rc::new(FakeIdentityResolver::default());
        let add_invocations = calls();
        let router = router(&identity, vec![("add", recording_command(&add_invocations))]);

        router.handle_update(&an_update("/add 90 dinner")).unwrap();

        assert_eq!(
            add_invocations
                .borrow()
                .iter()
                .map(|it| it.args.clone())
                .collect::<Vec<_>>(),
            vec!["90 dinner"]
        );
    }

    #[test]
    fn resolves_the_senders_identity_and_records_them_as_a_member_of_the_group() {
        let identity = Rc::new(FakeIdentityResolver::default());
        let help_invocations = calls();
        let router = router(&identity, vec![("help", recording_command(&help_invocations))]);

        router.handle_update(&an_update("/help")).unwrap();

        let context = help_invocations.borrow()[0].clone();
        assert_eq!(context.member_id, MemberId::new(ALICE_TG_ID.to_string()));
        assert_eq!(context.group_id, GroupId::new(GROUP_CHAT_ID.to_string()));
        assert_eq!(context.external_user_id, "1");
        assert!(
            identity
                .group_memberships
                .borrow()
                .contains(&(context.group_id, context.member_id))
        );
    }

    #[test]
    fn does_not_trigger_a_different_commands_action() {
        let identity = Rc::new(FakeIdentityResolver::default());
        let help_invocations = calls();
        let router = router(&identity, vec![("help", recording_command(&help_invocations))]);

        router.handle_update(&an_update("/start")).unwrap();

        assert!(help_invocations.borrow().is_empty());
    }

    #[test]
    fn ignores_an_unrecognized_command_creating_no_identity() {
        let identity = Rc::new(FakeIdentityResolver::default());
        let router = router(&identity, vec![("help", ignoring_command())]);

        router.handle_update(&an_update("/unknown")).unwrap();

        assert!(identity.resolved_member_ids.borrow().is_empty());
    }

    #[test]
    fn ignores_plain_non_command_chat_creating_no_identity() {
        let identity = Rc::new(FakeIdentityResolver::default());
        let help_invocations = calls();
        let router = router(&identity, vec![("help", recording_command(&help_invocations))]);

        router.handle_update(&an_update("just chatting")).unwrap();

        assert!(help_invocations.borrow().is_empty());
        assert!(identity.resolved_member_ids.borrow().is_empty());
    }

    #[test]
    fn ignores_updates_that_carry_no_message_or_no_sender() {
        let identity = Rc::new(FakeIdentityResolver::default());
        let help_invocations = calls();
        let router = router(&identity, vec![("help", recording_command(&help_invocations))]);

        router
            .handle_update(&TgUpdate {
                update_id: 1,
                message: None,
                callback_query: None,
                my_chat_member: None,
            })
            .unwrap();
        router
            .handle_update(&message_update(TgMessage {
                from: None,
                ..text_in(chat(GROUP_CHAT_ID, "group"), "/help")
            }))
            .unwrap();

        assert!(help_invocations.borrow().is_empty());
    }
}

mod group_chat_replies {
    use super::*;

    #[test]
    fn treats_a_reply_to_a_tracked_message_as_input_to_the_flow() {
        let identity = Rc::new(FakeIdentityResolver::default());
        let replies = calls();
        let router = router(&identity, vec![]).with_reply(tracking_everything(recording_reply(&replies)));

        router.handle_update(&a_reply_to_message_3("50")).unwrap();

        let context = replies.borrow()[0].clone();
        assert_eq!(
            (context.chat_id, context.reply_to_message_id, context.text.as_str()),
            (GROUP_CHAT_ID, 3, "50")
        );
    }

    #[test]
    fn resolves_the_senders_identity_when_dispatching_a_tracked_reply() {
        let identity = Rc::new(FakeIdentityResolver::default());
        let replies = calls();
        let router = router(&identity, vec![]).with_reply(tracking_everything(recording_reply(&replies)));

        router.handle_update(&a_reply_to_message_3("50")).unwrap();

        let context = replies.borrow()[0].clone();
        assert_eq!(context.member_id, MemberId::new(ALICE_TG_ID.to_string()));
        assert_eq!(context.group_id, GroupId::new(GROUP_CHAT_ID.to_string()));
        assert!(
            identity
                .group_memberships
                .borrow()
                .contains(&(context.group_id, context.member_id))
        );
    }

    #[test]
    fn ignores_a_reply_to_an_untracked_message_creating_no_identity() {
        let identity = Rc::new(FakeIdentityResolver::default());
        let replies = calls();
        let router = router(&identity, vec![]).with_reply(recording_reply(&replies));

        router.handle_update(&a_reply_to_message_3("50")).unwrap();

        assert!(replies.borrow().is_empty());
        assert!(identity.resolved_member_ids.borrow().is_empty());
    }

    #[test]
    fn ignores_a_command_as_a_reply_even_when_sent_as_one() {
        let identity = Rc::new(FakeIdentityResolver::default());
        let replies = calls();
        let help_invocations = calls();
        let router = router(&identity, vec![("help", recording_command(&help_invocations))])
            .with_reply(recording_reply(&replies));

        router.handle_update(&a_reply_to_message_3("/help")).unwrap();

        assert_eq!(help_invocations.borrow().len(), 1);
        assert!(replies.borrow().is_empty());
    }

    #[test]
    fn ignores_plain_text_that_isnt_a_reply_to_anything() {
        let identity = Rc::new(FakeIdentityResolver::default());
        let replies = calls();
        let router = router(&identity, vec![]).with_reply(tracking_everything(recording_reply(&replies)));

        router.handle_update(&an_update("just chatting")).unwrap();

        assert!(replies.borrow().is_empty());
    }
}

mod group_chat_inline_buttons {
    use super::*;

    #[test]
    fn routes_a_tap_to_the_general_flow_when_no_dedicated_action_matches() {
        let identity = Rc::new(FakeIdentityResolver::default());
        let received = calls();
        let router = router(&identity, vec![]).with_callbacks(CallbackRouting {
            flow_handler: Some(recording_callback(&received)),
            ..Default::default()
        });

        router
            .handle_update(&a_tap("cbq1", Some(message_42()), Some("split:mode:equal")))
            .unwrap();

        let context = received.borrow()[0].clone();
        assert_eq!(context.chat_id, GROUP_CHAT_ID);
        assert_eq!(context.callback_query_id, "cbq1");
        assert_eq!(context.message_id, 42);
        assert_eq!(context.data, "split:mode:equal");
    }

    #[test]
    fn routes_a_tap_with_a_dedicated_action_to_that_action_instead_of_the_general_flow() {
        let identity = Rc::new(FakeIdentityResolver::default());
        let static_callbacks = calls();
        let flow_callbacks = calls();
        let router = router(&identity, vec![]).with_callbacks(CallbackRouting {
            flow_handler: Some(recording_callback(&flow_callbacks)),
            static_handlers: HashMap::from([("help".to_string(), recording_callback(&static_callbacks))]),
        });

        router
            .handle_update(&a_tap("cbq1", Some(message_42()), Some("help")))
            .unwrap();

        assert_eq!(
            static_callbacks
                .borrow()
                .iter()
                .map(|it| it.data.clone())
                .collect::<Vec<_>>(),
            vec!["help"]
        );
        assert!(flow_callbacks.borrow().is_empty());
    }

    #[test]
    fn resolves_the_senders_identity_when_routing_a_tap() {
        let identity = Rc::new(FakeIdentityResolver::default());
        let received = calls();
        let router = router(&identity, vec![]).with_callbacks(CallbackRouting {
            flow_handler: Some(recording_callback(&received)),
            ..Default::default()
        });

        router
            .handle_update(&a_tap("cbq1", Some(message_42()), Some("split:mode:equal")))
            .unwrap();

        let context = received.borrow()[0].clone();
        assert_eq!(context.member_id, MemberId::new(ALICE_TG_ID.to_string()));
        assert_eq!(context.group_id, GroupId::new(GROUP_CHAT_ID.to_string()));
        assert!(
            identity
                .group_memberships
                .borrow()
                .contains(&(context.group_id, context.member_id))
        );
    }

    #[test]
    fn ignores_a_tap_with_no_underlying_message_or_no_payload() {
        let identity = Rc::new(FakeIdentityResolver::default());
        let received = calls();
        let router = router(&identity, vec![]).with_callbacks(CallbackRouting {
            flow_handler: Some(recording_callback(&received)),
            ..Default::default()
        });

        router.handle_update(&a_tap("cbq1", None, Some("x"))).unwrap();
        router.handle_update(&a_tap("cbq2", Some(message_42()), None)).unwrap();

        assert!(received.borrow().is_empty());
    }
}

mod private_chat_commands {
    use super::*;

    #[test]
    fn routes_a_recognized_command_to_its_dm_action() {
        let identity = Rc::new(FakeIdentityResolver::default());
        let dm_invocations = calls();
        let router = router(&identity, vec![("start", ignoring_command())]).with_dm(DmRouting {
            handlers: HashMap::from([("start".to_string(), recording_dm(&dm_invocations))]),
            fallback_handler: None,
        });

        router.handle_update(&a_dm("/start")).unwrap();

        assert_eq!(
            dm_invocations.borrow().iter().map(|it| it.chat_id).collect::<Vec<_>>(),
            vec![DM_CHAT_ID]
        );
    }

    #[test]
    fn falls_back_to_the_discovery_flow_for_an_unrecognized_command() {
        let identity = Rc::new(FakeIdentityResolver::default());
        let fallback_invocations = calls();
        let router = router(&identity, vec![]).with_dm(DmRouting {
            handlers: HashMap::new(),
            fallback_handler: Some(recording_dm(&fallback_invocations)),
        });

        router.handle_update(&a_dm("/split")).unwrap();

        assert_eq!(
            fallback_invocations
                .borrow()
                .iter()
                .map(|it| it.args.clone())
                .collect::<Vec<_>>(),
            vec![""]
        );
    }

    #[test]
    fn falls_back_to_the_discovery_flow_for_plain_text() {
        let identity = Rc::new(FakeIdentityResolver::default());
        let fallback_invocations = calls();
        let router = router(&identity, vec![]).with_dm(DmRouting {
            handlers: HashMap::new(),
            fallback_handler: Some(recording_dm(&fallback_invocations)),
        });

        router.handle_update(&a_dm("hi there")).unwrap();

        assert_eq!(
            fallback_invocations
                .borrow()
                .iter()
                .map(|it| it.chat_id)
                .collect::<Vec<_>>(),
            vec![DM_CHAT_ID]
        );
    }

    #[test]
    fn resolves_the_senders_identity_via_a_dm_command_without_resolving_a_group() {
        let identity = Rc::new(FakeIdentityResolver::default());
        let dm_invocations = calls();
        let router = router(&identity, vec![("start", ignoring_command())]).with_dm(DmRouting {
            handlers: HashMap::from([("start".to_string(), recording_dm(&dm_invocations))]),
            fallback_handler: None,
        });

        router.handle_update(&a_dm("/start")).unwrap();

        assert_eq!(
            dm_invocations.borrow()[0].member_id,
            MemberId::new(ALICE_TG_ID.to_string())
        );
        assert!(identity.resolved_group_ids.borrow().is_empty());
    }

    #[test]
    fn ignores_an_unrecognized_command_when_no_fallback_is_configured_creating_no_identity() {
        let identity = Rc::new(FakeIdentityResolver::default());
        let router = router(&identity, vec![]);

        router.handle_update(&a_dm("/split")).unwrap();

        assert!(identity.resolved_member_ids.borrow().is_empty());
    }
}

mod the_bots_own_group_membership_changing {
    use super::*;

    #[test]
    fn being_added_to_a_group_is_treated_as_joining() {
        let identity = Rc::new(FakeIdentityResolver::default());
        let joins = calls();

        joins_into(&identity, &joins)
            .handle_update(&membership_change(
                chat(JOINED_GROUP_CHAT_ID, "supergroup"),
                "left",
                "member",
            ))
            .unwrap();

        assert_eq!(
            joins.borrow().iter().map(|it| it.chat_id).collect::<Vec<_>>(),
            vec![JOINED_GROUP_CHAT_ID]
        );
    }

    #[test]
    fn resolves_a_group_identity_for_the_chat_that_was_joined() {
        let identity = Rc::new(FakeIdentityResolver::default());
        let joins = calls();

        joins_into(&identity, &joins)
            .handle_update(&membership_change(
                chat(JOINED_GROUP_CHAT_ID, "supergroup"),
                "left",
                "member",
            ))
            .unwrap();

        assert_eq!(
            joins.borrow()[0].group_id,
            GroupId::new(JOINED_GROUP_CHAT_ID.to_string())
        );
    }

    #[test]
    fn ignores_being_added_to_a_channel_thats_not_joining_a_group() {
        let identity = Rc::new(FakeIdentityResolver::default());
        let joins = calls();

        joins_into(&identity, &joins)
            .handle_update(&membership_change(
                chat(JOINED_GROUP_CHAT_ID, "channel"),
                "left",
                "administrator",
            ))
            .unwrap();

        assert!(joins.borrow().is_empty());
    }

    #[test]
    fn ignores_being_removed_from_a_group_thats_not_joining_one() {
        let identity = Rc::new(FakeIdentityResolver::default());
        let joins = calls();

        joins_into(&identity, &joins)
            .handle_update(&membership_change(
                chat(JOINED_GROUP_CHAT_ID, "supergroup"),
                "member",
                "left",
            ))
            .unwrap();

        assert!(joins.borrow().is_empty());
    }

    #[test]
    fn ignores_a_user_starting_the_bot_in_a_private_chat_thats_not_joining_a_group() {
        let identity = Rc::new(FakeIdentityResolver::default());
        let joins = calls();

        joins_into(&identity, &joins)
            .handle_update(&membership_change(chat(DM_CHAT_ID, "private"), "left", "member"))
            .unwrap();

        assert!(joins.borrow().is_empty());
    }
}
