use split_core::MemberId;
use split_telegram::commands::MembersCommand;

use super::{context, sent};
use crate::support::World;

fn command(w: &World) -> MembersCommand {
    MembersCommand::new(w.member_repository.clone(), w.platform_directory.clone(), w.api.clone())
}

#[test]
fn lists_no_members_when_the_group_is_empty() {
    let w = World::new();
    let group = w.group("-100001");

    command(&w)
        .handle(&context(&MemberId::new("m1"), "1", &group, ""))
        .unwrap();

    assert_eq!(w.api.sent_messages(), vec![sent("No members yet.")]);
}

#[test]
fn lists_members_already_in_the_group_by_display_name_when_no_username_is_known() {
    let w = World::new();
    let alice = w.member("1", None, "Alice");
    let group = w.group("-100001");
    w.joined(&group, std::slice::from_ref(&alice));

    command(&w).handle(&context(&alice, "1", &group, "")).unwrap();

    assert_eq!(w.api.sent_messages(), vec![sent("Members:\n\n• Alice")]);
}

#[test]
fn lists_members_by_username_alongside_their_display_name_once_one_is_known() {
    let w = World::new();
    let alice = w.member("1", Some("alice_w"), "Alice");
    let group = w.group("-100001");
    w.joined(&group, std::slice::from_ref(&alice));

    command(&w).handle(&context(&alice, "1", &group, "")).unwrap();

    assert_eq!(w.api.sent_messages(), vec![sent("Members:\n\n• @alice_w (Alice)")]);
}

#[test]
fn escapes_a_display_name_shown_next_to_a_username() {
    let w = World::new();
    let alice = w.member("1", Some("alice_w"), "A & B");
    let group = w.group("-100001");
    w.joined(&group, std::slice::from_ref(&alice));

    command(&w).handle(&context(&alice, "1", &group, "")).unwrap();

    assert_eq!(w.api.sent_messages(), vec![sent("Members:\n\n• @alice_w (A &amp; B)")]);
}
