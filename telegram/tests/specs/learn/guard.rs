use split_telegram::api::TgChat;
use split_telegram::poll::PollLoop;

use crate::support::{OWNER_ID, World, group_chat, private_chat};

const KEEP_FIRST: &str = "learn:digest:2026-12-28:1:keep";
const ADD_TO_A_GROUP: &str =
    "#2 bot: I only work inside group chats — add me to one first.\n     [➕ Add me to a group]";

fn split_bot(w: &World) -> PollLoop {
    PollLoop::new(w.api.clone(), w.split_router())
}

fn with_delivered_digest() -> World {
    let w = World::new();
    w.import(&[("lock-file", 3)]);
    w.poll();
    assert_eq!(w.api.sent_rich_messages().len(), 1);
    w
}

#[test]
fn everyone_else_sees_the_bot_they_see_today() {
    let cases: [(&str, TgChat, &str, &str); 4] = [
        ("bobby", private_chat(2), ADD_TO_A_GROUP, "2"),
        ("bobby", group_chat(), "[bobby] /rank", "-100"),
        ("alice", group_chat(), "[alice] /rank", "-100"),
        ("bobby", private_chat(OWNER_ID), ADD_TO_A_GROUP, "1"),
    ];
    for (actor, chat, rank_reply, name) in cases {
        let ranked = with_delivered_digest();
        let tapped = with_delivered_digest();
        let split_ranked = with_delivered_digest();
        let split_tapped = with_delivered_digest();
        split_ranked.run_bot(split_bot(&split_ranked));
        split_tapped.run_bot(split_bot(&split_tapped));
        let before = ranked.vocabulary();

        for w in [&ranked, &split_ranked] {
            w.says_in(chat.clone(), actor, "/rank");
        }
        for w in [&tapped, &split_tapped] {
            w.taps_in(chat.clone(), actor, 1, KEEP_FIRST);
        }

        assert_eq!(ranked.chat(), split_ranked.chat(), "{actor} in {name}");
        assert_eq!(tapped.chat(), split_tapped.chat(), "{actor} in {name}");
        assert_eq!(ranked.chat_tail(1), rank_reply, "{actor} in {name}");
        assert_eq!(
            tapped.chat_tail(1),
            format!("(alert to {actor}: \"This split is no longer active.\")"),
            "{actor} in {name}"
        );
        assert_eq!(ranked.vocabulary(), before, "{actor} in {name}");
        assert_eq!(tapped.vocabulary(), before, "{actor} in {name}");
    }
}

#[test]
fn the_owner_still_gets_the_split_bots_private_replies() {
    let w = World::new();
    let split = World::new();
    split.run_bot(split_bot(&split));

    for world in [&w, &split] {
        world.owner_says("/start");
        world.owner_says("hi");
        world.owner_says("/nosuch");
    }

    assert_eq!(w.api.sent_messages().len(), 3);
    assert_eq!(w.chat(), split.chat());
}

#[test]
fn without_an_owner_the_bot_is_the_split_bot() {
    let w = World::new();
    w.import(&[("lock-file", 3)]);
    w.run_bot(split_bot(&w));

    w.owner_says("/rank");

    assert_eq!(
        w.chat(),
        "[alice] /rank\n#1 bot: I only work inside group chats — add me to one first.\n     [➕ Add me to a group]"
    );
}
