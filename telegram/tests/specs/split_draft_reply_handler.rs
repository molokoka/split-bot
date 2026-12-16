use split_core::{ExpenseRepository, MemberId};
use split_telegram::splitflow::{SplitDraftField, SplitFlowStage};

use crate::support::{GroupOf, World};

// Alice joined to the group; Bobby known, since the tests mention him by text, but never added as a member.
fn alice_in_group_with_bobby_known(w: &World) -> GroupOf {
    let group = w.personas().alice().bobby().known();
    w.joined(&group.group_id, &[group.alice()]);
    group
}

fn start_split(w: &World, args: &str) {
    w.split_command.handle(&w.command_context("alice", args)).unwrap();
}

fn answer(w: &World, member_id: &MemberId, reply_to_message_id: i64, text: &str) {
    w.draft_handler
        .handle(&w.reply_context(member_id, reply_to_message_id, text))
        .unwrap();
}

fn answer_as_invoker(w: &World, member_id: &MemberId, text: &str) {
    let prompt_id = w.current_draft().unwrap().prompt_message_id;
    answer(w, member_id, prompt_id, text);
}

mod advancing_the_draft_one_field_at_a_time {
    use super::*;

    #[test]
    fn completing_description_amount_then_participants_starts_the_mode_choice_flow() {
        let w = World::new();
        let group = alice_in_group_with_bobby_known(&w);

        start_split(&w, "");
        answer_as_invoker(&w, &group.alice(), "dinner");
        assert_eq!(w.current_draft().map(|it| it.awaiting), Some(SplitDraftField::Amount));
        answer_as_invoker(&w, &group.alice(), "90");
        assert_eq!(
            w.current_draft().map(|it| it.awaiting),
            Some(SplitDraftField::Participants)
        );
        answer_as_invoker(&w, &group.alice(), "@bobby");

        assert!(w.expense_repository.list_active(&group.group_id).unwrap().is_empty());
        let flow = w.current_flow().unwrap();
        assert_eq!(flow.stage, SplitFlowStage::ChoosingMode);
        assert_eq!(flow.participant_ids, vec![group.alice(), group.bobby()]);
    }

    #[test]
    fn each_answer_replaces_the_previous_prompt_with_the_next_question() {
        let w = World::new();
        let group = alice_in_group_with_bobby_known(&w);

        start_split(&w, "");
        answer_as_invoker(&w, &group.alice(), "dinner");
        answer_as_invoker(&w, &group.alice(), "90 EUR");

        assert_eq!(
            w.api
                .sent_force_reply_prompts()
                .into_iter()
                .map(|it| it.1)
                .collect::<Vec<_>>(),
            vec![
                "What's this expense for? Reply with a short description, e.g. \"dinner\".",
                "How much, and in what currency? Reply with an amount, e.g. 90 or 90 EUR (defaults to USD).",
                "Who split this with you? Reply with their usernames, e.g. <code>@alice @bob</code> — they'll need to send me /start first so I recognize them.",
            ]
        );
        assert_eq!(w.drafts().len(), 1);
        assert_eq!(w.current_draft().unwrap().prompt_message_id, 3);
    }

    #[test]
    fn an_empty_description_reply_doesnt_advance_the_draft() {
        let w = World::new();
        let group = w.personas().alice().in_group();

        start_split(&w, "");
        answer_as_invoker(&w, &group.alice(), "   ");

        let draft = w.current_draft().unwrap();
        assert_eq!(draft.awaiting, SplitDraftField::Description);
        assert_eq!(draft.description, None);
        assert_eq!(
            w.api.sent_texts(),
            vec!["That's empty — reply with a short description, e.g. \"dinner\"."]
        );
    }

    #[test]
    fn an_invalid_amount_reply_doesnt_advance_the_draft() {
        let w = World::new();
        let group = w.personas().alice().in_group();

        start_split(&w, "dinner");
        answer_as_invoker(&w, &group.alice(), "not a number");

        let draft = w.current_draft().unwrap();
        assert_eq!(draft.awaiting, SplitDraftField::Amount);
        assert_eq!(draft.amount, None);
        assert_eq!(
            w.api.sent_texts(),
            vec![
                "That doesn't look like an amount — reply with a positive number with at most 2 decimal places, optionally followed by a currency, e.g. 42.50 or 42.50 EUR."
            ]
        );
    }

    #[test]
    fn an_amount_reply_at_the_cap_advances_the_draft() {
        let w = World::new();
        let group = w.personas().alice().in_group();

        start_split(&w, "dinner");
        answer_as_invoker(&w, &group.alice(), "1000000000.00 EUR");

        let draft = w.current_draft().unwrap();
        assert_eq!(draft.amount, Some(100_000_000_000));
        assert_eq!(draft.awaiting, SplitDraftField::Participants);
    }

    #[test]
    fn an_amount_reply_above_the_cap_doesnt_advance_the_draft() {
        let w = World::new();
        let group = w.personas().alice().in_group();

        start_split(&w, "dinner");
        answer_as_invoker(&w, &group.alice(), "1000000000.01");

        let draft = w.current_draft().unwrap();
        assert_eq!(draft.awaiting, SplitDraftField::Amount);
        assert_eq!(draft.amount, None);
        assert_eq!(w.api.sent_texts(), vec!["Amounts can be at most 1000000000.00."]);
    }

    #[test]
    fn an_amount_reply_can_override_the_currency() {
        let w = World::new();
        let group = w.personas().alice().in_group();

        start_split(&w, "dinner");
        answer_as_invoker(&w, &group.alice(), "90 EUR");

        let draft = w.current_draft().unwrap();
        assert_eq!(draft.amount, Some(9000));
        assert_eq!(draft.currency, "EUR");
        assert_eq!(draft.awaiting, SplitDraftField::Participants);
    }

    #[test]
    fn an_answer_without_mentions_at_the_participants_step_asks_again() {
        let w = World::new();
        let group = w.personas().alice().in_group();

        start_split(&w, "90 dinner");
        answer_as_invoker(&w, &group.alice(), "bobby");

        assert_eq!(
            w.current_draft().map(|it| it.awaiting),
            Some(SplitDraftField::Participants)
        );
        assert_eq!(
            w.api.sent_texts(),
            vec!["Mention at least one participant, e.g. <code>@alice @bob</code>."]
        );
    }
}

mod finishing_the_draft {
    use super::*;

    #[test]
    fn an_equal_keyword_carried_through_the_draft_finishes_without_a_mode_choice_tap() {
        let w = World::new();
        let group = alice_in_group_with_bobby_known(&w);

        start_split(&w, "equal @bobby");
        answer_as_invoker(&w, &group.alice(), "dinner");
        answer_as_invoker(&w, &group.alice(), "90");

        assert_eq!(w.current_draft(), None);
        w.expense_created_with(&[("alice", 4500), ("bobby", 4500)]);
    }

    #[test]
    fn participants_named_in_a_reply_join_the_group_so_the_confirmation_names_them() {
        let w = World::new();
        let group = alice_in_group_with_bobby_known(&w);

        start_split(&w, "equal 90 dinner");
        answer_as_invoker(&w, &group.alice(), "@bobby");

        assert_eq!(
            w.api.sent_texts().last().unwrap(),
            "Expense added:\n\n@alice paid 90.00 USD for <b>dinner</b>, split equally: @alice (45.00), @bobby (45.00)"
        );
    }

    #[test]
    fn an_unrecognized_mention_at_the_participants_step_errors_and_clears_the_draft() {
        let w = World::new();
        let group = w.personas().alice().in_group();

        start_split(&w, "90 dinner");
        answer_as_invoker(&w, &group.alice(), "@stranger");

        assert!(w.expense_repository.list_active(&group.group_id).unwrap().is_empty());
        assert_eq!(
            w.api.sent_texts().last().unwrap(),
            "I don't recognize <code>@stranger</code> yet — ask them to run /start with me first."
        );
    }
}

mod authorization {
    use super::*;

    #[test]
    fn a_reply_from_someone_other_than_the_invoker_is_ignored() {
        let w = World::new();
        let group = w.personas().alice().bobby().in_group();

        start_split(&w, "");
        let draft_before = w.current_draft().unwrap();
        answer(&w, &group.bobby(), draft_before.prompt_message_id, "dinner");

        assert_eq!(w.current_draft(), Some(draft_before));
    }
}
