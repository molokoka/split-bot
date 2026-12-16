use split_core::{GroupId, MemberId};
use split_telegram::splitflow::{
    SPLIT_MODE_PROMPT, SplitDraftField, SplitFlowStage, split_draft_prompt_text, split_mode_keyboard,
};

use super::sent;
use crate::support::World;

fn alice_and_bobby_member_only(w: &World) -> (MemberId, MemberId, GroupId) {
    let alice = w.member("1", Some("alice"), "Alice");
    let group = w.group("-100001");
    w.set_group_id(group.clone());
    w.joined(&group, std::slice::from_ref(&alice));
    let bobby = w.member("2", Some("bobby"), "Bob");
    (alice, bobby, group)
}

fn alice_and_bobby_both_members(w: &World) -> (MemberId, MemberId, GroupId) {
    let (alice, bobby, group) = alice_and_bobby_member_only(w);
    w.joined(&group, std::slice::from_ref(&bobby));
    (alice, bobby, group)
}

fn alice_only(w: &World) -> (MemberId, GroupId) {
    let alice = w.member("1", Some("alice"), "Alice");
    let group = w.group("-100001");
    w.set_group_id(group.clone());
    w.joined(&group, std::slice::from_ref(&alice));
    (alice, group)
}

fn send_split(w: &World, args: &str) {
    w.split_command.handle(&w.command_context("alice", args)).unwrap();
}

#[test]
fn starts_a_split_mode_choice_flow_for_the_sender_and_mentioned_members() {
    let w = World::new();
    let (alice, bobby, group) = alice_and_bobby_member_only(&w);

    send_split(&w, "90 dinner @bobby");

    assert!(w.active_expenses().is_empty());
    assert_eq!(w.api.sent_messages(), vec![sent(SPLIT_MODE_PROMPT)]);
    assert_eq!(w.api.sent_keyboards(), vec![Some(split_mode_keyboard())]);
    let flow = w.current_flow().unwrap();
    assert_eq!(flow.invoker_id, alice);
    assert_eq!(flow.group_id, group);
    assert_eq!(flow.amount, 9000);
    assert_eq!(flow.currency, "USD");
    assert_eq!(flow.description, "dinner");
    assert_eq!(flow.participant_ids, vec![alice, bobby]);
    assert_eq!(flow.stage, SplitFlowStage::ChoosingMode);
    assert_eq!(flow.prompt_message_id, 1);
}

#[test]
fn replies_with_an_error_and_doesnt_start_a_flow_for_an_unrecognized_mention() {
    let w = World::new();
    w.member("1", Some("alice"), "Alice");
    w.set_group_id(w.group("-100001"));

    send_split(&w, "90 dinner @stranger");

    assert!(w.active_expenses().is_empty());
    assert!(w.states().is_empty());
    assert_eq!(
        w.api.sent_messages(),
        vec![sent(
            "I don't recognize <code>@stranger</code> yet — ask them to run /start with me first."
        )]
    );
}

#[test]
fn the_equal_keyword_creates_the_expense_immediately_no_flow() {
    let w = World::new();
    alice_and_bobby_member_only(&w);

    send_split(&w, "equal 90 dinner @bobby");

    w.expense_created_with(&[("alice", 4500), ("bobby", 4500)]);
    assert!(w.states().is_empty());
}

#[test]
fn per_mention_amounts_create_the_exact_split_expense_immediately_no_flow() {
    let w = World::new();
    alice_and_bobby_member_only(&w);

    send_split(&w, "90 dinner @bobby 40");

    w.expense_created_with(&[("alice", 5000), ("bobby", 4000)]);
    assert!(w.states().is_empty());
}

#[test]
fn per_mention_amounts_that_add_up_to_more_than_the_total_are_refused() {
    let w = World::new();
    alice_and_bobby_member_only(&w);

    send_split(&w, "90 dinner @bobby 95");

    assert!(w.active_expenses().is_empty());
    assert_eq!(
        w.api.sent_messages(),
        vec![sent(
            "The amounts given (95.00 USD) add up to more than the total (90.00 USD)."
        )]
    );
}

#[test]
fn a_parse_error_is_sent_back_as_is() {
    let w = World::new();
    alice_and_bobby_member_only(&w);

    send_split(&w, "equal 90 dinner @bobby 40");

    assert_eq!(
        w.api.sent_messages(),
        vec![sent(
            "You said <code>equal</code> but gave specific amounts — did you mean <code>exact</code>?"
        )]
    );
}

#[test]
fn an_amount_with_more_than_two_decimals_fails_without_starting_anything() {
    let w = World::new();
    let (alice, _, group) = alice_and_bobby_member_only(&w);

    let result = w.split_command.handle(&split_telegram::router::CommandContext {
        chat_id: -100,
        member_id: alice,
        external_user_id: "1".into(),
        group_id: group,
        args: "12.345 dinner @bobby".into(),
    });

    assert!(result.is_err());
    assert!(w.states().is_empty());
    assert!(w.api.sent_messages().is_empty());
}

#[test]
fn the_exact_keyword_with_no_per_mention_amounts_jumps_straight_into_entering_amounts() {
    let w = World::new();
    alice_and_bobby_member_only(&w);

    send_split(&w, "exact 90 dinner @bobby");

    assert!(w.active_expenses().is_empty());
    assert_eq!(
        w.current_flow().map(|it| it.stage),
        Some(SplitFlowStage::EnteringAmounts)
    );
}

#[test]
fn a_bare_split_starts_the_guided_draft_asking_for_the_description_first() {
    let w = World::new();
    alice_only(&w);

    send_split(&w, "");

    let draft = w.current_draft().unwrap();
    assert_eq!(draft.awaiting, SplitDraftField::Description);
    assert_eq!(draft.description, None);
    assert_eq!(draft.amount, None);
    assert!(draft.mention_usernames.is_empty());
    assert_eq!(
        w.api.sent_force_reply_prompts(),
        vec![(-100, split_draft_prompt_text(SplitDraftField::Description, "USD", &[]))]
    );
}

#[test]
fn split_dinner_starts_the_guided_draft_with_the_description_pre_filled_asking_for_the_amount() {
    let w = World::new();
    alice_only(&w);

    send_split(&w, "dinner");

    let draft = w.current_draft().unwrap();
    assert_eq!(draft.awaiting, SplitDraftField::Amount);
    assert_eq!(draft.description.as_deref(), Some("dinner"));
}

#[test]
fn split_90_dinner_with_no_mentions_asks_for_participants_listing_known_group_members() {
    let w = World::new();
    alice_and_bobby_both_members(&w);

    send_split(&w, "90 dinner");

    assert_eq!(
        w.current_draft().map(|it| it.awaiting),
        Some(SplitDraftField::Participants)
    );
    assert_eq!(
        w.api.sent_force_reply_prompts(),
        vec![(
            -100,
            "Who split this with you? Reply with their usernames. Members:\n\n• @bobby".to_string()
        )]
    );
}

#[test]
fn split_at_bobby_starts_the_guided_draft_with_participants_pre_filled_asking_for_the_description() {
    let w = World::new();
    alice_and_bobby_member_only(&w);

    send_split(&w, "@bobby");

    let draft = w.current_draft().unwrap();
    assert_eq!(draft.awaiting, SplitDraftField::Description);
    assert_eq!(draft.mention_usernames, vec!["bobby"]);
}

#[test]
fn a_draft_with_an_amount_it_cant_store_still_asks_its_question_first() {
    let w = World::new();
    alice_only(&w);

    let result = w.split_command.handle(&w.command_context("alice", "12.345 dinner"));

    assert!(result.is_err());
    assert_eq!(w.api.sent_force_reply_prompts().len(), 1);
    assert!(w.states().is_empty());
}

#[test]
fn a_total_at_the_cap_starts_the_flow() {
    let w = World::new();
    alice_and_bobby_member_only(&w);

    send_split(&w, "1000000000.00 dinner @bobby");

    assert_eq!(w.current_flow().unwrap().amount, 100_000_000_000);
}

#[test]
fn a_total_above_the_cap_is_refused_without_starting_a_flow() {
    let w = World::new();
    alice_and_bobby_member_only(&w);

    send_split(&w, "1000000000.01 dinner @bobby");

    assert!(w.states().is_empty());
    assert_eq!(
        w.api.sent_messages(),
        vec![sent("Amounts can be at most 1000000000.00.")]
    );
}

#[test]
fn a_total_above_the_cap_is_refused_without_starting_a_draft() {
    let w = World::new();
    alice_and_bobby_member_only(&w);

    send_split(&w, "1000000000.01 dinner");

    assert!(w.states().is_empty());
    assert_eq!(
        w.api.sent_messages(),
        vec![sent("Amounts can be at most 1000000000.00.")]
    );
}

#[test]
fn a_per_mention_amount_at_the_cap_creates_the_expense() {
    let w = World::new();
    alice_and_bobby_member_only(&w);

    send_split(&w, "1000000000.00 dinner @bobby 1000000000.00");

    w.expense_created_with(&[("alice", 0), ("bobby", 100_000_000_000)]);
}

#[test]
fn a_per_mention_amount_above_the_cap_is_refused() {
    let w = World::new();
    alice_and_bobby_member_only(&w);

    send_split(&w, "1 dinner @bobby 1000000000.01");

    assert!(w.active_expenses().is_empty());
    assert!(w.states().is_empty());
    assert_eq!(
        w.api.sent_messages(),
        vec![sent("Amounts can be at most 1000000000.00.")]
    );
}
