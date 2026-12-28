use indexmap::IndexMap;
use split_core::{GroupId, Member, MemberId};
use split_telegram::api::{
    InlineKeyboardButton, InlineKeyboardMarkup, InputRichMessage, RichBlock, RichBlockTableCell,
};
use split_telegram::formatting::name_of;
use split_telegram::splitflow::{
    PendingSplit, SPLIT_CANCEL_DATA, SPLIT_CONFIRM_DATA, SPLIT_MODE_EQUAL_DATA, SPLIT_MODE_EXACT_DATA, SplitDraftField,
    SplitFlowStage, build_pending_splits_message, pending_splits_keyboard, split_actions_keyboard, split_actions_text,
    split_amount_prompt_text, split_amounts_table, split_draft_prompt_text, split_is_ready_to_confirm,
    split_mode_keyboard, split_participant_keyboard, split_pick_data,
};

use crate::support::blocks_of;

fn alice() -> Member {
    Member {
        id: MemberId::new("alice"),
        display_name: "Alice".into(),
    }
}

fn bob() -> Member {
    Member {
        id: MemberId::new("bob"),
        display_name: "Bob".into(),
    }
}

fn amounts(entries: &[(&Member, i64)]) -> IndexMap<MemberId, i64> {
    entries
        .iter()
        .map(|(member, cents)| (member.id.clone(), *cents))
        .collect()
}

fn table_cells(message: &InputRichMessage) -> Vec<Vec<RichBlockTableCell>> {
    match blocks_of(message) {
        [RichBlock::Table(table)] => table.cells.clone(),
        other => panic!("expected a single table, got {other:?}"),
    }
}

fn a_flow(prompt_message_id: i64, amounts_entered: IndexMap<MemberId, i64>) -> PendingSplit {
    PendingSplit {
        amounts_entered,
        ..PendingSplit::new(
            alice().id,
            GroupId::new("g1"),
            9000,
            "USD",
            "dinner",
            vec![alice().id, bob().id],
            prompt_message_id,
            SplitFlowStage::EnteringAmounts,
        )
    }
}

#[test]
fn split_mode_keyboard_offers_equal_and_exact_no_force_reply() {
    assert_eq!(
        split_mode_keyboard(),
        InlineKeyboardMarkup {
            inline_keyboard: vec![vec![
                InlineKeyboardButton::callback("Equal", SPLIT_MODE_EQUAL_DATA),
                InlineKeyboardButton::callback("Exact", SPLIT_MODE_EXACT_DATA),
            ]],
        }
    );
}

#[test]
fn split_amounts_table_shows_a_dash_for_unfilled_amounts_and_the_amount_for_filled_ones() {
    let members = [alice(), bob()];
    let table = split_amounts_table(
        &[alice().id, bob().id],
        &amounts(&[(&alice(), 5000)]),
        &name_of(&members),
        &IndexMap::new(),
        "USD",
    );

    assert_eq!(
        table_cells(&table),
        vec![
            vec![
                RichBlockTableCell::header("Person"),
                RichBlockTableCell::header("Amount")
            ],
            vec![RichBlockTableCell::new("Alice"), RichBlockTableCell::new("50.00 USD")],
            vec![RichBlockTableCell::new("Bob"), RichBlockTableCell::new("—")],
        ]
    );
}

#[test]
fn split_participant_keyboard_relabels_a_participants_button_once_they_have_an_amount_without_disabling_it() {
    let members = [alice(), bob()];
    let keyboard = split_participant_keyboard(
        &[alice().id, bob().id],
        &amounts(&[(&alice(), 5000)]),
        &name_of(&members),
        &IndexMap::new(),
        "USD",
    );

    assert_eq!(
        keyboard,
        InlineKeyboardMarkup {
            inline_keyboard: vec![
                vec![InlineKeyboardButton::callback("Alice ✓ 50.00 USD", split_pick_data(0))],
                vec![InlineKeyboardButton::callback("Bob", split_pick_data(1))],
            ],
        }
    );
}

#[test]
fn split_amount_prompt_text_asks_for_the_given_names_share() {
    assert_eq!(
        split_amount_prompt_text("@alice"),
        "How much is @alice's share? Reply to this message with an amount."
    );
}

#[test]
fn split_draft_prompt_text_asks_for_the_description_and_the_amount() {
    assert_eq!(
        split_draft_prompt_text(SplitDraftField::Description, "USD", &[]),
        "What's this expense for? Reply with a short description, e.g. \"dinner\"."
    );
    assert_eq!(
        split_draft_prompt_text(SplitDraftField::Amount, "EUR", &[]),
        "How much, and in what currency? Reply with an amount, e.g. 90 or 90 EUR (defaults to EUR)."
    );
}

#[test]
fn split_draft_prompt_text_for_participants_asks_them_to_onboard_with_start_when_no_one_is_known_yet() {
    assert_eq!(
        split_draft_prompt_text(SplitDraftField::Participants, "USD", &[]),
        "Who split this with you? Reply with their usernames, e.g. <code>@alice @bob</code> — they'll need to send me /start first so I recognize them."
    );
}

#[test]
fn split_draft_prompt_text_for_participants_lists_known_usernames_as_a_bulleted_unescaped_list() {
    assert_eq!(
        split_draft_prompt_text(
            SplitDraftField::Participants,
            "USD",
            &["julia".to_string(), "marco".to_string()]
        ),
        "Who split this with you? Reply with their usernames. Members:\n\n• @julia\n• @marco"
    );
}

#[test]
fn split_actions_text_shows_the_running_total_against_the_expense_amount() {
    assert_eq!(
        split_actions_text(&amounts(&[(&alice(), 5000)]), 9000, "USD"),
        "Entered 50.00 USD of 90.00 USD"
    );
}

#[test]
fn split_actions_keyboard_omits_confirm_when_can_confirm_is_false() {
    assert_eq!(
        split_actions_keyboard(false),
        InlineKeyboardMarkup {
            inline_keyboard: vec![vec![InlineKeyboardButton::callback("Cancel", SPLIT_CANCEL_DATA)]]
        }
    );
}

#[test]
fn split_actions_keyboard_shows_confirm_when_can_confirm_is_true() {
    assert_eq!(
        split_actions_keyboard(true),
        InlineKeyboardMarkup {
            inline_keyboard: vec![vec![
                InlineKeyboardButton::callback("Cancel", SPLIT_CANCEL_DATA),
                InlineKeyboardButton::callback("Confirm", SPLIT_CONFIRM_DATA),
            ]],
        }
    );
}

#[test]
fn split_is_ready_to_confirm_is_false_until_every_participant_has_an_amount() {
    assert!(!split_is_ready_to_confirm(
        &[alice().id, bob().id],
        &amounts(&[(&alice(), 5000)]),
        9000
    ));
}

#[test]
fn split_is_ready_to_confirm_is_false_when_amounts_are_all_entered_but_dont_sum_to_the_total() {
    assert!(!split_is_ready_to_confirm(
        &[alice().id, bob().id],
        &amounts(&[(&alice(), 5000), (&bob(), 3000)]),
        9000
    ));
}

#[test]
fn split_is_ready_to_confirm_is_true_once_amounts_are_all_entered_and_sum_to_the_total() {
    assert!(split_is_ready_to_confirm(
        &[alice().id, bob().id],
        &amounts(&[(&alice(), 5000), (&bob(), 4000)]),
        9000
    ));
}

#[test]
fn build_pending_splits_message_lists_each_flows_description_amount_and_per_participant_status() {
    let flow = a_flow(1, amounts(&[(&alice(), 5000)]));

    let message = build_pending_splits_message(&[flow], &[alice(), bob()], &IndexMap::new());

    assert_eq!(
        table_cells(&message),
        vec![
            vec![
                RichBlockTableCell::header("Split"),
                RichBlockTableCell::header("Status")
            ],
            vec![
                RichBlockTableCell::new("dinner\n90.00 USD"),
                RichBlockTableCell::new("Alice 50.00 USD\nBob —")
            ],
        ]
    );
}

#[test]
fn build_pending_splits_message_says_so_when_theres_nothing_open() {
    assert_eq!(
        build_pending_splits_message(&[], &[], &IndexMap::new()),
        InputRichMessage::paragraph("No pending splits.")
    );
}

#[test]
fn pending_splits_keyboard_has_one_button_per_flow_encoding_its_prompt_message_id() {
    assert_eq!(
        pending_splits_keyboard(&[a_flow(7, IndexMap::new())]),
        InlineKeyboardMarkup {
            inline_keyboard: vec![vec![InlineKeyboardButton::callback(
                "Enter your amount — dinner",
                "pending:enter:7"
            )]],
        }
    );
}
