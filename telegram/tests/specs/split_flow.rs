// End-to-end split flows, asserted on the chat they produce. An edited message shows its latest text
// where it was first sent, so the message a tap changed appears above the tap that changed it.
use indexmap::IndexMap;
use split_telegram::splitflow::SplitFlowStage;

use crate::support::World;

fn amounts(w: &World, entries: &[(&str, i64)]) -> IndexMap<split_core::MemberId, i64> {
    entries.iter().map(|(actor, cents)| (w.id_of(actor), *cents)).collect()
}

#[test]
fn the_full_equal_split_flow_choose_equal_expense_created_immediately() {
    let w = World::new();
    w.alice_and_bobby_in_group();

    w.split("alice", "90 dinner @bobby");
    w.tap("alice", "Equal", None);

    assert_eq!(
        w.chat(),
        "[alice] /split 90 dinner @bobby
#1 bot: Expense added:

     @alice paid 90.00 USD for <b>dinner</b>, split equally: @alice (45.00), @bobby (45.00)
[alice] taps [Equal] on #1"
    );
    w.expense_created_with(&[("alice", 4500), ("bobby", 4500)]);
    assert_eq!(w.current_flow(), None);
}

#[test]
fn the_full_exact_split_flow_choose_exact_enter_both_amounts_confirm() {
    let w = World::new();
    w.alice_and_bobby_in_group();

    w.split("alice", "90 dinner @bobby");
    w.tap("alice", "Exact", None);
    w.tap("alice", "@alice", None);
    w.reply_to_prompt("alice", "50");
    w.tap("alice", "@bobby", None);
    w.reply_to_prompt("alice", "40");
    w.tap("alice", "Confirm", None);

    assert_eq!(
        w.chat(),
        "[alice] /split 90 dinner @bobby
#1 bot: Expense added:

     @alice paid 90.00 USD for <b>dinner</b>, split by exact amounts: @alice (50.00), @bobby (40.00)
[alice] taps [Exact] on #1
[alice] taps [@alice] on #1
#4 bot (force reply): How much is @alice's share? Reply to this message with an amount.
[alice] ↳#4 50
[alice] taps [@bobby] on #1
#6 bot (force reply): How much is @bobby's share? Reply to this message with an amount.
[alice] ↳#6 40
#7 bot: Expense added:

     @alice paid 90.00 USD for <b>dinner</b>, split by exact amounts: @alice (50.00), @bobby (40.00)
[alice] taps [Confirm] on #7"
    );
    w.expense_created_with(&[("alice", 5000), ("bobby", 4000)]);
    assert_eq!(w.current_flow(), None);
}

#[test]
fn choosing_exact_auto_advances_through_participants_with_no_manual_taps_needed() {
    let w = World::new();
    w.alice_and_bobby_in_group();

    w.split("alice", "90 dinner @bobby");
    w.tap("alice", "Exact", None);
    w.reply_to_prompt("alice", "50");
    w.reply_to_prompt("alice", "40");
    w.tap("alice", "Confirm", None);

    assert_eq!(
        w.chat(),
        "[alice] /split 90 dinner @bobby
#1 bot: Expense added:

     @alice paid 90.00 USD for <b>dinner</b>, split by exact amounts: @alice (50.00), @bobby (40.00)
[alice] taps [Exact] on #1
#3 bot (force reply): How much is @alice's share? Reply to this message with an amount.
[alice] ↳#3 50
#5 bot (force reply): How much is @bobby's share? Reply to this message with an amount.
[alice] ↳#5 40
#6 bot: Expense added:

     @alice paid 90.00 USD for <b>dinner</b>, split by exact amounts: @alice (50.00), @bobby (40.00)
[alice] taps [Confirm] on #6"
    );
    w.expense_created_with(&[("alice", 5000), ("bobby", 4000)]);
}

#[test]
fn a_participant_answers_their_own_auto_advanced_prompt_and_the_expense_reflects_it() {
    let w = World::new();
    w.alice_and_bobby_in_group();

    w.split("alice", "90 dinner @bobby");
    w.tap("alice", "Exact", None);
    w.reply_to_prompt("alice", "50");
    w.reply_to_prompt("bobby", "40");
    w.tap("alice", "Confirm", None);

    assert_eq!(
        w.chat(),
        "[alice] /split 90 dinner @bobby
#1 bot: Expense added:

     @alice paid 90.00 USD for <b>dinner</b>, split by exact amounts: @alice (50.00), @bobby (40.00)
[alice] taps [Exact] on #1
#3 bot (force reply): How much is @alice's share? Reply to this message with an amount.
[alice] ↳#3 50
#5 bot (force reply): How much is @bobby's share? Reply to this message with an amount.
[bobby] ↳#5 40
#6 bot: Expense added:

     @alice paid 90.00 USD for <b>dinner</b>, split by exact amounts: @alice (50.00), @bobby (40.00)
[alice] taps [Confirm] on #6"
    );
    w.expense_created_with(&[("alice", 5000), ("bobby", 4000)]);
}

#[test]
fn a_participant_finds_the_split_via_expenses_pending_and_answers_the_prompt_it_hands_them() {
    let w = World::new();
    w.alice_and_bobby_in_group();

    w.split("alice", "90 dinner @bobby");
    w.tap("alice", "Exact", None);
    w.expenses_pending("bobby");
    w.tap("bobby", "Enter your amount — dinner", None);
    w.reply_to_prompt("bobby", "40");

    assert_eq!(
        w.chat(),
        "[alice] /split 90 dinner @bobby
#1 bot:
     | Person | Amount    |
     | @alice | —         |
     | @bobby | 40.00 USD |
     [@alice]
     [@bobby ✓ 40.00 USD]
[alice] taps [Exact] on #1
#3 bot (force reply): How much is @alice's share? Reply to this message with an amount.
[bobby] /expenses pending
#4 bot:
     | Split     | Status   |
     | dinner    | @alice — |
     | 90.00 USD | @bobby — |
     [Enter your amount — dinner]
[bobby] taps [Enter your amount — dinner] on #4
#5 bot: @alice, someone else is entering their amount now — tap \"Enter your amount\" again when you're ready.
#6 bot (force reply): How much is @bobby's share? Reply to this message with an amount.
[bobby] ↳#6 40
#7 bot: Entered 40.00 USD of 90.00 USD
     [Cancel]"
    );
    assert_eq!(
        w.current_flow().unwrap().amounts_entered,
        amounts(&w, &[("bobby", 4000)])
    );
}

#[test]
fn claiming_a_row_while_someone_else_has_an_outstanding_prompt_keeps_their_prompt_and_warns_them() {
    let w = World::new();
    w.alice_and_bobby_in_group();

    w.split("alice", "90 dinner @bobby");
    w.tap("alice", "Exact", None);
    w.tap("bobby", "@bobby", None);
    w.reply_to_prompt("bobby", "40");

    // #3 is still in the chat: alice's prompt was kept, not deleted out from under her.
    assert_eq!(
        w.chat(),
        "[alice] /split 90 dinner @bobby
#1 bot:
     | Person | Amount    |
     | @alice | —         |
     | @bobby | 40.00 USD |
     [@alice]
     [@bobby ✓ 40.00 USD]
[alice] taps [Exact] on #1
#3 bot (force reply): How much is @alice's share? Reply to this message with an amount.
[bobby] taps [@bobby] on #1
#4 bot: @alice, someone else is entering their amount now — tap \"Enter your amount\" again when you're ready.
#5 bot (force reply): How much is @bobby's share? Reply to this message with an amount.
[bobby] ↳#5 40
#6 bot: Entered 40.00 USD of 90.00 USD
     [Cancel]"
    );
}

#[test]
fn re_entering_a_participants_amount_before_confirming_overwrites_the_earlier_value() {
    let w = World::new();
    w.alice_and_bobby_in_group();

    w.split("alice", "90 dinner @bobby");
    w.tap("alice", "Exact", None);
    w.reply_to_prompt("alice", "50");
    w.reply_to_prompt("alice", "40");
    w.tap("alice", "@alice ✓ 50.00 USD", None);
    w.reply_to_prompt("alice", "60");

    // 60 + 40 overshoots 90, so Confirm is gone from the actions message.
    assert_eq!(
        w.chat(),
        "[alice] /split 90 dinner @bobby
#1 bot:
     | Person | Amount    |
     | @alice | 60.00 USD |
     | @bobby | 40.00 USD |
     [@alice ✓ 60.00 USD]
     [@bobby ✓ 40.00 USD]
[alice] taps [Exact] on #1
#3 bot (force reply): How much is @alice's share? Reply to this message with an amount.
[alice] ↳#3 50
#5 bot (force reply): How much is @bobby's share? Reply to this message with an amount.
[alice] ↳#5 40
[alice] taps [@alice ✓ 50.00 USD] on #1
#7 bot (force reply): How much is @alice's share? Reply to this message with an amount.
[alice] ↳#7 60
#8 bot: Entered 100.00 USD of 90.00 USD
     [Cancel]"
    );
    assert_eq!(
        w.current_flow().unwrap().amounts_entered,
        amounts(&w, &[("alice", 6000), ("bobby", 4000)])
    );
}

#[test]
fn a_second_split_coexists_with_the_first_still_pending_flow() {
    let w = World::new();
    w.alice_and_bobby_in_group();

    w.split("alice", "30 coffee @bobby");
    w.split("alice", "90 dinner @bobby");
    w.tap("alice", "Equal", Some(w.flow_for("coffee").unwrap().prompt_message_id));

    // Confirming coffee left dinner's mode prompt untouched and still waiting.
    assert_eq!(
        w.chat(),
        "[alice] /split 30 coffee @bobby
#1 bot: Expense added:

     @alice paid 30.00 USD for <b>coffee</b>, split equally: @alice (15.00), @bobby (15.00)
[alice] /split 90 dinner @bobby
#2 bot: How should this be split?
     [Equal] [Exact]
[alice] taps [Equal] on #1"
    );
    w.expense_created_with(&[("alice", 1500), ("bobby", 1500)]);
    assert_eq!(w.flow_for("dinner").unwrap().stage, SplitFlowStage::ChoosingMode);
}

#[test]
fn cancelling_one_of_two_concurrent_flows_leaves_the_others_amounts_untouched() {
    let w = World::new();
    w.alice_and_bobby_in_group();

    w.split("alice", "30 coffee @bobby");
    let coffee_prompt_message_id = w.flow_for("coffee").unwrap().prompt_message_id;
    w.tap("alice", "Exact", Some(coffee_prompt_message_id));
    w.reply_to_prompt("alice", "15");

    w.split("alice", "90 dinner @bobby");
    w.tap("alice", "Exact", Some(w.flow_for("dinner").unwrap().prompt_message_id));
    w.tap("alice", "Cancel", w.flow_for("dinner").unwrap().actions_message_id);

    // Coffee's table, actions and @bobby's open prompt all survive dinner's cancellation.
    assert_eq!(
        w.chat(),
        "[alice] /split 30 coffee @bobby
#1 bot:
     | Person | Amount    |
     | @alice | 15.00 USD |
     | @bobby | —         |
     [@alice ✓ 15.00 USD]
     [@bobby]
[alice] taps [Exact] on #1
#3 bot (force reply): How much is @alice's share? Reply to this message with an amount.
[alice] ↳#3 15
#4 bot: Entered 15.00 USD of 30.00 USD
     [Cancel]
#5 bot (force reply): How much is @bobby's share? Reply to this message with an amount.
[alice] /split 90 dinner @bobby
#6 bot: Split cancelled.
[alice] taps [Exact] on #6
#7 bot: Split cancelled.
[alice] taps [Cancel] on #7"
    );
    assert_eq!(w.flow_for("dinner"), None);
    assert_eq!(
        w.flow_for("coffee").unwrap().amounts_entered,
        amounts(&w, &[("alice", 1500)])
    );
}
