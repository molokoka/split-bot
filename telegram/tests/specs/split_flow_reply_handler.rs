use indexmap::IndexMap;
use split_core::MemberId;
use split_telegram::splitflow::{PendingSplit, SplitFlowStage, SplitState};

use crate::support::World;

const INVALID_AMOUNT_MESSAGE: &str =
    "That doesn't look like an amount — reply with a positive number with at most 2 decimal places, e.g. 42.50.";

fn an_entering_amounts_flow(
    w: &World,
    invoker_id: &MemberId,
    participant_ids: Vec<MemberId>,
    pending_participant_id: Option<MemberId>,
    pending_prompt_message_id: Option<i64>,
) -> PendingSplit {
    PendingSplit {
        actions_message_id: Some(2),
        pending_participant_id,
        pending_prompt_message_id,
        ..PendingSplit::new(
            invoker_id.clone(),
            w.group_id(),
            9000,
            "USD",
            "dinner",
            participant_ids,
            1,
            SplitFlowStage::EnteringAmounts,
        )
    }
}

fn reply(w: &World, member_id: &MemberId, reply_to_message_id: i64, text: &str) {
    w.reply_handler
        .handle(&w.reply_context(member_id, reply_to_message_id, text))
        .unwrap();
}

fn amounts(entries: &[(&MemberId, i64)]) -> IndexMap<MemberId, i64> {
    entries.iter().map(|(id, cents)| ((*id).clone(), *cents)).collect()
}

fn reply_is_rejected_as_invalid_amount(text: &str) {
    let w = World::new();
    let group = w.personas().alice().known();
    let pending = an_entering_amounts_flow(&w, &group.alice(), vec![group.alice()], Some(group.alice()), Some(3));
    w.set_flow(pending.clone());

    reply(&w, &group.alice(), 3, text);

    assert_eq!(w.states(), vec![SplitState::Split(pending)]);
    assert_eq!(w.api.sent_texts(), vec![INVALID_AMOUNT_MESSAGE]);
}

mod entering_an_amount_advances_the_flow {
    use super::*;

    #[test]
    fn fills_in_the_pending_participant_edits_both_messages_and_auto_advances_to_the_next_unfilled_one() {
        let w = World::new();
        let group = w.personas().alice().bobby().in_group();
        w.set_flow(an_entering_amounts_flow(
            &w,
            &group.alice(),
            vec![group.alice(), group.bobby()],
            Some(group.bobby()),
            Some(3),
        ));

        reply(&w, &group.alice(), 3, "40");

        let flow = w.current_flow().unwrap();
        assert_eq!(flow.amounts_entered, amounts(&[(&group.bobby(), 4000)]));
        assert_eq!(flow.pending_participant_id, Some(group.alice()));
        assert_eq!(
            w.api
                .sent_force_reply_prompts()
                .into_iter()
                .map(|it| it.1)
                .collect::<Vec<_>>(),
            vec!["How much is @alice's share? Reply to this message with an amount."]
        );
        let edited = w.api.edited_rich_messages();
        assert_eq!(edited.len(), 1);
        assert_eq!((edited[0].0, edited[0].1), (-100, 1));
        assert_eq!(w.api.deleted_messages(), vec![(-100, 2)]);
        assert_eq!(
            w.api.sent_messages().iter().map(|it| it.0).collect::<Vec<_>>(),
            vec![-100]
        );
        assert_eq!(flow.actions_message_id, Some(1));
        assert_eq!(flow.pending_prompt_message_id, Some(2));
    }

    #[test]
    fn does_not_auto_advance_to_the_next_participant_when_the_reply_was_for_a_manually_picked_one() {
        let w = World::new();
        let group = w.personas().alice().bobby().in_group();
        w.set_flow(PendingSplit {
            pending_is_auto_advance: false,
            ..an_entering_amounts_flow(
                &w,
                &group.alice(),
                vec![group.alice(), group.bobby()],
                Some(group.bobby()),
                Some(3),
            )
        });

        reply(&w, &group.alice(), 3, "40");

        let flow = w.current_flow().unwrap();
        assert_eq!(flow.amounts_entered, amounts(&[(&group.bobby(), 4000)]));
        assert_eq!(flow.pending_participant_id, None);
        assert_eq!(flow.pending_prompt_message_id, None);
        assert!(w.api.sent_force_reply_prompts().is_empty());
    }

    #[test]
    fn stops_advancing_and_waits_for_confirm_once_every_participant_has_an_amount() {
        let w = World::new();
        let group = w.personas().alice().in_group();
        w.set_flow(an_entering_amounts_flow(
            &w,
            &group.alice(),
            vec![group.alice()],
            Some(group.alice()),
            Some(3),
        ));

        reply(&w, &group.alice(), 3, "90");

        let flow = w.current_flow().unwrap();
        assert_eq!(flow.amounts_entered, amounts(&[(&group.alice(), 9000)]));
        assert_eq!(flow.pending_participant_id, None);
        assert_eq!(flow.pending_prompt_message_id, None);
        assert!(w.api.sent_force_reply_prompts().is_empty());
        assert_eq!(w.api.deleted_messages(), vec![(-100, 2)]);
        assert_eq!(flow.actions_message_id, Some(1));
    }

    #[test]
    fn accepts_any_number_kotlin_would_have_read_as_a_valid_amount() {
        let w = World::new();
        let group = w.personas().alice().in_group();
        w.set_flow(an_entering_amounts_flow(
            &w,
            &group.alice(),
            vec![group.alice()],
            Some(group.alice()),
            Some(3),
        ));

        reply(&w, &group.alice(), 3, " 1e1 ");

        assert_eq!(
            w.current_flow().unwrap().amounts_entered,
            amounts(&[(&group.alice(), 1000)])
        );
    }

    #[test]
    fn accepts_an_amount_at_the_cap() {
        let w = World::new();
        let group = w.personas().alice().in_group();
        w.set_flow(an_entering_amounts_flow(
            &w,
            &group.alice(),
            vec![group.alice()],
            Some(group.alice()),
            Some(3),
        ));

        reply(&w, &group.alice(), 3, "1000000000.00");

        assert_eq!(
            w.current_flow().unwrap().amounts_entered,
            amounts(&[(&group.alice(), 100_000_000_000)])
        );
    }
}

mod validating_the_entered_amount {
    use super::*;

    #[test]
    fn an_invalid_amount_reply_doesnt_touch_state_and_asks_again() {
        reply_is_rejected_as_invalid_amount("not a number");
    }

    #[test]
    fn a_reply_with_more_than_2_decimal_places_doesnt_touch_state_and_asks_again() {
        reply_is_rejected_as_invalid_amount("33.333");
    }

    #[test]
    fn a_non_positive_amount_reply_doesnt_touch_state_and_asks_again() {
        reply_is_rejected_as_invalid_amount("-5");
    }

    #[test]
    fn an_amount_reply_above_the_cap_doesnt_touch_state_and_says_so() {
        let w = World::new();
        let group = w.personas().alice().known();
        let pending = an_entering_amounts_flow(&w, &group.alice(), vec![group.alice()], Some(group.alice()), Some(3));
        w.set_flow(pending.clone());

        reply(&w, &group.alice(), 3, "1000000000.01");

        assert_eq!(w.states(), vec![SplitState::Split(pending)]);
        assert_eq!(w.api.sent_texts(), vec!["Amounts can be at most 1000000000.00."]);
    }

    #[test]
    fn a_reply_with_non_ascii_digits_doesnt_touch_state_and_asks_again() {
        reply_is_rejected_as_invalid_amount("٤٠");
    }
}

mod who_may_answer {
    use super::*;

    #[test]
    fn ignores_a_reply_from_someone_other_than_the_invoker() {
        let w = World::new();
        let group = w.personas().alice().bobby().in_group();
        let pending = an_entering_amounts_flow(
            &w,
            &group.alice(),
            vec![group.alice(), group.bobby()],
            Some(group.alice()),
            Some(3),
        );
        w.set_flow(pending.clone());

        reply(&w, &group.bobby(), 3, "40");

        assert_eq!(w.states(), vec![SplitState::Split(pending)]);
        assert!(w.api.sent_messages().is_empty());
    }

    #[test]
    fn lets_a_named_participant_who_isnt_the_invoker_answer_their_own_auto_advanced_prompt() {
        let w = World::new();
        let group = w.personas().alice().bobby().in_group();
        w.set_flow(an_entering_amounts_flow(
            &w,
            &group.alice(),
            vec![group.alice(), group.bobby()],
            Some(group.bobby()),
            Some(3),
        ));

        reply(&w, &group.bobby(), 3, "45.00");

        assert_eq!(
            w.current_flow().unwrap().amounts_entered,
            amounts(&[(&group.bobby(), 4500)])
        );
    }

    #[test]
    fn ignores_a_reply_from_someone_who_is_neither_the_invoker_nor_the_pending_participant() {
        let w = World::new();
        let group = w.personas().alice().bobby().carol().in_group();
        w.set_flow(an_entering_amounts_flow(
            &w,
            &group.alice(),
            vec![group.alice(), group.bobby(), group.carol()],
            Some(group.bobby()),
            Some(3),
        ));

        reply(&w, &group.carol(), 3, "45.00");

        assert!(w.current_flow().unwrap().amounts_entered.is_empty());
    }
}

mod targeting_the_right_prompt {
    use super::*;

    #[test]
    fn ignores_a_reply_to_the_wrong_message() {
        let w = World::new();
        let group = w.personas().alice().known();
        let pending = an_entering_amounts_flow(&w, &group.alice(), vec![group.alice()], Some(group.alice()), Some(3));
        w.set_flow(pending.clone());

        reply(&w, &group.alice(), 999, "40");

        assert_eq!(w.states(), vec![SplitState::Split(pending)]);
    }

    #[test]
    fn ignores_a_reply_when_no_participant_is_pending() {
        let w = World::new();
        let group = w.personas().alice().known();
        let pending = an_entering_amounts_flow(&w, &group.alice(), vec![group.alice()], None, None);
        w.set_flow(pending.clone());

        reply(&w, &group.alice(), 1, "40");

        assert_eq!(w.states(), vec![SplitState::Split(pending)]);
    }
}
