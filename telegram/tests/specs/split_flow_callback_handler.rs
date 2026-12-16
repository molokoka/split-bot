use indexmap::IndexMap;
use split_core::{ExpenseRepository, GroupId, MemberId};
use split_telegram::splitflow::{
    PendingSplit, SPLIT_CANCEL_DATA, SPLIT_CONFIRM_DATA, SPLIT_MODE_EQUAL_DATA, SPLIT_MODE_EXACT_DATA, SplitFlowStage,
    pending_split_enter_data, split_pick_data,
};

use crate::support::World;

// Every flow in this file starts life showing its mode-choice or amounts prompt on this message.
const FLOW_PROMPT_MESSAGE_ID: i64 = 1;
// The handler ignores which message a pending-list entry lives on, so any id will do.
const PENDING_LIST_MESSAGE_ID: i64 = 999;

fn a_choosing_mode_flow(invoker_id: &MemberId, group_id: &GroupId, participant_ids: Vec<MemberId>) -> PendingSplit {
    PendingSplit::new(
        invoker_id.clone(),
        group_id.clone(),
        9000,
        "USD",
        "dinner",
        participant_ids,
        FLOW_PROMPT_MESSAGE_ID,
        SplitFlowStage::ChoosingMode,
    )
}

fn an_entering_amounts_flow(invoker_id: &MemberId, group_id: &GroupId, participant_ids: Vec<MemberId>) -> PendingSplit {
    PendingSplit {
        stage: SplitFlowStage::EnteringAmounts,
        actions_message_id: Some(2),
        ..a_choosing_mode_flow(invoker_id, group_id, participant_ids)
    }
}

fn amounts(entries: &[(&MemberId, i64)]) -> IndexMap<MemberId, i64> {
    entries.iter().map(|(id, cents)| ((*id).clone(), *cents)).collect()
}

fn tap(w: &World, member_id: &MemberId, message_id: i64, data: &str) {
    w.tap_data(&w.name_of(member_id), message_id, data);
}

// The keyboard encodes a participant's position, so look it up rather than hard-code it.
fn pick(w: &World, participant: &MemberId, tapped_by: &MemberId, message_id: i64) {
    let index = w
        .current_flow()
        .unwrap()
        .participant_ids
        .iter()
        .position(|it| it == participant)
        .unwrap();
    tap(w, tapped_by, message_id, &split_pick_data(index));
}

fn enter_from_pending_list(w: &World, tapped_by: &MemberId) {
    tap(
        w,
        tapped_by,
        PENDING_LIST_MESSAGE_ID,
        &pending_split_enter_data(FLOW_PROMPT_MESSAGE_ID),
    );
}

fn no_expenses(w: &World, group_id: &GroupId) -> bool {
    w.expense_repository.list_active(group_id).unwrap().is_empty()
}

mod a_tap_against_a_flow_that_can_no_longer_be_found {
    use super::*;

    #[test]
    fn is_answered_but_ignored_when_the_chat_has_no_pending_flow() {
        let w = World::new();
        let group = w.personas().alice().known();

        tap(&w, &group.alice(), 1, SPLIT_MODE_EQUAL_DATA);

        assert_eq!(
            w.chat(),
            "[alice] taps [split:mode:equal] on #1\n(alert to alice: \"This split is no longer active.\")"
        );
        assert!(no_expenses(&w, &group.group_id));
    }

    #[test]
    fn is_rejected_when_it_targets_a_stale_superseded_flow_message() {
        let w = World::new();
        let group = w.personas().alice().known();
        let stale_prompt_message_id = 5;
        w.set_flow(PendingSplit {
            amount: 3000,
            description: "coffee".into(),
            prompt_message_id: stale_prompt_message_id,
            ..a_choosing_mode_flow(&group.alice(), &group.group_id, vec![group.alice()])
        });

        tap(&w, &group.alice(), 1, SPLIT_MODE_EQUAL_DATA);

        assert_eq!(
            w.chat(),
            "[alice] taps [split:mode:equal] on #1\n(alert to alice: \"This split is no longer active.\")"
        );
        assert!(no_expenses(&w, &group.group_id));
        assert_eq!(
            w.current_flow().map(|it| it.prompt_message_id),
            Some(stale_prompt_message_id)
        );
    }

    #[test]
    fn is_rejected_when_the_button_doesnt_fit_the_flows_stage() {
        let w = World::new();
        let group = w.personas().alice().known();
        w.set_flow(a_choosing_mode_flow(
            &group.alice(),
            &group.group_id,
            vec![group.alice()],
        ));

        tap(&w, &group.alice(), 1, SPLIT_CONFIRM_DATA);

        assert_eq!(
            w.chat(),
            "[alice] taps [split:confirm] on #1\n(alert to alice: \"This split is no longer active.\")"
        );
        assert_eq!(w.current_flow().map(|it| it.stage), Some(SplitFlowStage::ChoosingMode));
    }
}

mod choosing_a_split_mode {
    use super::*;

    #[test]
    fn creates_an_equal_split_expense_and_clears_the_flow_when_equal_is_chosen() {
        let w = World::new();
        let group = w.personas().alice().bobby().in_group();
        w.set_flow(a_choosing_mode_flow(
            &group.alice(),
            &group.group_id,
            vec![group.alice(), group.bobby()],
        ));

        tap(&w, &group.alice(), 1, SPLIT_MODE_EQUAL_DATA);

        w.expense_created_with(&[("alice", 4500), ("bobby", 4500)]);
        let edited = w.api.edited_messages();
        assert_eq!(edited.len(), 1);
        assert_eq!((edited[0].0, edited[0].1), (-100, FLOW_PROMPT_MESSAGE_ID));
        assert_eq!(w.current_flow(), None);
    }

    #[test]
    fn switches_to_entering_amounts_and_sends_an_actions_message_when_exact_is_chosen() {
        let w = World::new();
        let group = w.personas().alice().bobby().in_group();
        w.set_flow(a_choosing_mode_flow(
            &group.alice(),
            &group.group_id,
            vec![group.alice(), group.bobby()],
        ));

        tap(&w, &group.alice(), 1, SPLIT_MODE_EXACT_DATA);

        assert!(no_expenses(&w, &group.group_id));
        let edited = w.api.edited_rich_messages();
        assert_eq!(edited.len(), 1);
        assert_eq!((edited[0].0, edited[0].1), (-100, FLOW_PROMPT_MESSAGE_ID));
        assert_eq!(
            w.api.sent_messages().iter().map(|it| it.0).collect::<Vec<_>>(),
            vec![-100]
        );
        let flow = w.current_flow().unwrap();
        assert_eq!(flow.stage, SplitFlowStage::EnteringAmounts);
        assert_eq!(flow.actions_message_id, Some(1));
        assert!(flow.amounts_entered.is_empty());
    }

    #[test]
    fn rejects_a_mode_choice_from_anyone_other_than_the_person_who_started_the_split() {
        let w = World::new();
        let group = w.personas().alice().bobby().known();
        w.set_flow(a_choosing_mode_flow(
            &group.alice(),
            &group.group_id,
            vec![group.alice(), group.bobby()],
        ));

        tap(&w, &group.bobby(), 1, SPLIT_MODE_EQUAL_DATA);

        assert!(no_expenses(&w, &group.group_id));
        assert_eq!(w.current_flow().map(|it| it.stage), Some(SplitFlowStage::ChoosingMode));
        assert_eq!(
            w.api.answered_callbacks(),
            vec![(
                "cbq1".to_string(),
                Some("Only the person who started this split can do that.".to_string()),
                true
            )]
        );
    }
}

mod assigning_who_enters_an_amount_next {
    use super::*;

    #[test]
    fn records_the_picked_participant_as_pending_and_prompts_them() {
        let w = World::new();
        let group = w.personas().alice().bobby().in_group();
        w.set_flow(an_entering_amounts_flow(
            &group.alice(),
            &group.group_id,
            vec![group.alice(), group.bobby()],
        ));

        pick(&w, &group.bobby(), &group.alice(), 1);

        let flow = w.current_flow().unwrap();
        assert_eq!(flow.pending_participant_id, Some(group.bobby()));
        assert_eq!(flow.pending_prompt_message_id, Some(1));
        assert_eq!(
            w.api.sent_force_reply_prompts(),
            vec![(
                -100,
                "How much is @bobby's share? Reply to this message with an amount.".to_string()
            )]
        );
    }

    #[test]
    fn deletes_your_own_stale_prompt_when_you_pick_a_different_participant_while_holding_the_pending_slot() {
        let w = World::new();
        let group = w.personas().alice().bobby().in_group();
        w.set_flow(PendingSplit {
            pending_participant_id: Some(group.alice()),
            pending_prompt_message_id: Some(99),
            ..an_entering_amounts_flow(&group.alice(), &group.group_id, vec![group.alice(), group.bobby()])
        });

        pick(&w, &group.bobby(), &group.alice(), 1);

        assert_eq!(w.api.deleted_messages(), vec![(-100, 99)]);
        assert!(w.api.sent_messages().is_empty());
        assert_eq!(w.current_flow().unwrap().pending_participant_id, Some(group.bobby()));
    }

    #[test]
    fn keeps_another_participants_prompt_and_warns_them_when_you_claim_your_own_row_instead() {
        let w = World::new();
        let group = w.personas().alice().bobby().in_group();
        w.set_flow(PendingSplit {
            pending_participant_id: Some(group.alice()),
            pending_prompt_message_id: Some(99),
            ..an_entering_amounts_flow(&group.alice(), &group.group_id, vec![group.alice(), group.bobby()])
        });

        pick(&w, &group.bobby(), &group.bobby(), 1);

        assert!(w.api.deleted_messages().is_empty());
        assert_eq!(
            w.api.sent_messages(),
            vec![(
                -100,
                "@alice, someone else is entering their amount now — tap \"Enter your amount\" again when you're ready."
                    .to_string()
            )]
        );
        let flow = w.current_flow().unwrap();
        assert_eq!(flow.pending_participant_id, Some(group.bobby()));
        assert_eq!(flow.pending_prompt_message_id, Some(2));
        assert_eq!(
            w.api.sent_force_reply_prompts(),
            vec![(
                -100,
                "How much is @bobby's share? Reply to this message with an amount.".to_string()
            )]
        );
    }

    #[test]
    fn deletes_the_stale_prompt_when_re_picking_the_participant_who_already_holds_it() {
        let w = World::new();
        let group = w.personas().alice().bobby().in_group();
        w.set_flow(PendingSplit {
            pending_participant_id: Some(group.alice()),
            pending_prompt_message_id: Some(99),
            ..an_entering_amounts_flow(&group.alice(), &group.group_id, vec![group.alice(), group.bobby()])
        });

        pick(&w, &group.alice(), &group.alice(), 1);

        assert_eq!(w.api.deleted_messages(), vec![(-100, 99)]);
        assert!(w.api.sent_messages().is_empty());
        assert_eq!(w.current_flow().unwrap().pending_participant_id, Some(group.alice()));
    }

    #[test]
    fn lets_a_participant_pick_their_own_row_out_of_turn_before_auto_advance_reaches_them() {
        let w = World::new();
        let group = w.personas().alice().bobby().in_group();
        w.set_flow(PendingSplit {
            pending_participant_id: Some(group.alice()),
            pending_prompt_message_id: Some(3),
            ..an_entering_amounts_flow(&group.alice(), &group.group_id, vec![group.alice(), group.bobby()])
        });

        pick(&w, &group.bobby(), &group.bobby(), 1);

        let updated = w.current_flow().unwrap();
        assert_eq!(updated.pending_participant_id, Some(group.bobby()));
        assert!(!updated.pending_is_auto_advance);
    }

    #[test]
    fn lets_a_participant_pick_their_own_row_again_after_auto_advance_has_moved_past_them_to_correct_it() {
        let w = World::new();
        let group = w.personas().alice().bobby().in_group();
        w.set_flow(PendingSplit {
            amounts_entered: amounts(&[(&group.bobby(), 4000)]),
            ..an_entering_amounts_flow(&group.alice(), &group.group_id, vec![group.alice(), group.bobby()])
        });

        pick(&w, &group.bobby(), &group.bobby(), 1);

        let updated = w.current_flow().unwrap();
        assert_eq!(updated.pending_participant_id, Some(group.bobby()));
        assert_eq!(updated.amounts_entered, amounts(&[(&group.bobby(), 4000)]));
    }

    #[test]
    fn rejects_a_participant_picking_someone_elses_row() {
        let w = World::new();
        let group = w.personas().alice().bobby().in_group();
        w.set_flow(PendingSplit {
            pending_participant_id: Some(group.alice()),
            pending_prompt_message_id: Some(3),
            ..an_entering_amounts_flow(&group.alice(), &group.group_id, vec![group.alice(), group.bobby()])
        });

        pick(&w, &group.alice(), &group.bobby(), 1);

        assert_eq!(w.current_flow().unwrap().pending_participant_id, Some(group.alice()));
        assert_eq!(
            w.chat(),
            "[bobby] taps [split:pick:0] on #1\n(alert to bobby: \"Only the person who started this split, or that participant, can do that.\")"
        );
    }

    #[test]
    fn rejects_a_pick_for_a_position_the_flow_doesnt_have() {
        let w = World::new();
        let group = w.personas().alice().in_group();
        w.set_flow(an_entering_amounts_flow(
            &group.alice(),
            &group.group_id,
            vec![group.alice()],
        ));

        tap(&w, &group.alice(), 1, &split_pick_data(5));
        tap(&w, &group.alice(), 1, "split:pick:x");

        assert_eq!(
            w.api
                .answered_callbacks()
                .into_iter()
                .map(|it| it.1)
                .collect::<Vec<_>>(),
            vec![Some("This split is no longer active.".to_string()); 2]
        );
    }
}

mod confirming_or_cancelling_the_split {
    use super::*;

    #[test]
    fn creates_the_exact_split_expense_once_amounts_are_entered_and_confirmed() {
        let w = World::new();
        let group = w.personas().alice().bobby().in_group();
        w.set_flow(PendingSplit {
            amounts_entered: amounts(&[(&group.alice(), 5000), (&group.bobby(), 4000)]),
            ..an_entering_amounts_flow(&group.alice(), &group.group_id, vec![group.alice(), group.bobby()])
        });

        tap(&w, &group.alice(), 2, SPLIT_CONFIRM_DATA);

        w.expense_created_with(&[("alice", 5000), ("bobby", 4000)]);
        assert_eq!(w.current_flow(), None);
    }

    #[test]
    fn refuses_to_confirm_amounts_that_dont_add_up_saying_why() {
        let w = World::new();
        let group = w.personas().alice().bobby().in_group();
        w.set_flow(PendingSplit {
            amounts_entered: amounts(&[(&group.alice(), 5000), (&group.bobby(), 3000)]),
            ..an_entering_amounts_flow(&group.alice(), &group.group_id, vec![group.alice(), group.bobby()])
        });

        tap(&w, &group.alice(), 2, SPLIT_CONFIRM_DATA);

        assert!(no_expenses(&w, &group.group_id));
        assert_eq!(
            w.api.answered_callbacks(),
            vec![(
                "cbq1".to_string(),
                Some("Exact split amounts sum to 80.00 but expense total is 90.00".to_string()),
                true
            )]
        );
    }

    #[test]
    fn clears_the_flow_without_creating_an_expense_when_cancelled() {
        let w = World::new();
        let group = w.personas().alice().known();
        w.set_flow(an_entering_amounts_flow(
            &group.alice(),
            &group.group_id,
            vec![group.alice()],
        ));

        tap(&w, &group.alice(), 2, SPLIT_CANCEL_DATA);

        assert!(no_expenses(&w, &group.group_id));
        assert_eq!(w.current_flow(), None);
    }

    #[test]
    fn deletes_an_outstanding_still_unanswered_prompt_when_cancelled() {
        let w = World::new();
        let group = w.personas().alice().known();
        w.set_flow(PendingSplit {
            pending_participant_id: Some(group.alice()),
            pending_prompt_message_id: Some(99),
            ..an_entering_amounts_flow(&group.alice(), &group.group_id, vec![group.alice()])
        });

        tap(&w, &group.alice(), 2, SPLIT_CANCEL_DATA);

        assert_eq!(w.api.deleted_messages(), vec![(-100, 99)]);
    }

    #[test]
    fn only_the_person_who_started_the_split_can_cancel_it() {
        let w = World::new();
        let group = w.personas().alice().bobby().in_group();
        w.set_flow(an_entering_amounts_flow(
            &group.alice(),
            &group.group_id,
            vec![group.alice(), group.bobby()],
        ));

        tap(&w, &group.bobby(), 2, SPLIT_CANCEL_DATA);

        assert!(w.current_flow().is_some());
        assert_eq!(
            w.api
                .answered_callbacks()
                .into_iter()
                .map(|it| it.1)
                .collect::<Vec<_>>(),
            vec![Some("Only the person who started this split can do that.".to_string())]
        );
    }
}

mod entering_an_amount_from_the_pending_list {
    use super::*;

    #[test]
    fn sends_a_fresh_prompt_to_the_participant_who_taps_their_row() {
        let w = World::new();
        let group = w.personas().alice().bobby().in_group();
        w.set_flow(an_entering_amounts_flow(
            &group.alice(),
            &group.group_id,
            vec![group.alice(), group.bobby()],
        ));

        enter_from_pending_list(&w, &group.bobby());

        assert_eq!(w.current_flow().unwrap().pending_participant_id, Some(group.bobby()));
        assert_eq!(
            w.api.sent_force_reply_prompts(),
            vec![(
                -100,
                "How much is @bobby's share? Reply to this message with an amount.".to_string()
            )]
        );
    }

    #[test]
    fn lets_a_participant_correct_an_amount_they_already_submitted() {
        let w = World::new();
        let group = w.personas().alice().bobby().in_group();
        w.set_flow(PendingSplit {
            amounts_entered: amounts(&[(&group.bobby(), 4000)]),
            ..an_entering_amounts_flow(&group.alice(), &group.group_id, vec![group.alice(), group.bobby()])
        });

        enter_from_pending_list(&w, &group.bobby());

        let updated = w.current_flow().unwrap();
        assert_eq!(updated.pending_participant_id, Some(group.bobby()));
        assert_eq!(updated.amounts_entered, amounts(&[(&group.bobby(), 4000)]));
    }

    #[test]
    fn rejects_a_tap_from_someone_who_isnt_a_participant_in_the_split() {
        let w = World::new();
        let group = w.personas().alice().bobby().in_group();
        let carol = w.carol();
        w.set_flow(an_entering_amounts_flow(
            &group.alice(),
            &group.group_id,
            vec![group.alice(), group.bobby()],
        ));

        enter_from_pending_list(&w, &carol);

        assert_eq!(w.current_flow().unwrap().pending_participant_id, None);
        assert_eq!(
            w.chat(),
            "[carol] taps [pending:enter:1] on #999\n(alert to carol: \"You're not part of this split.\")"
        );
    }

    #[test]
    fn shows_the_split_is_no_longer_active_when_it_was_already_closed_by_someone_else() {
        let w = World::new();
        let group = w.personas().alice().bobby().in_group();

        enter_from_pending_list(&w, &group.bobby());

        assert_eq!(
            w.chat(),
            "[bobby] taps [pending:enter:1] on #999\n(alert to bobby: \"This split is no longer active.\")"
        );
    }
}
