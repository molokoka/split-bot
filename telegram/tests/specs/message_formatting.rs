use indexmap::IndexMap;
use split_core::{
    BalanceHistoryEvent, DebtPayment, Expense, ExpenseId, ExpenseShare, GroupId, Member, MemberId, Settlement,
    SettlementId, SplitType,
};
use split_telegram::api::{InputRichMessage, RichBlock, RichBlockTableCell};
use split_telegram::formatting::{
    build_expense_list_message, build_history_message, build_settlement_list_message, format_all_balances,
    format_amount, format_balances, format_expense_confirmation, format_settle_suggestions, mention_name,
};

use crate::support::{at, blocks_of};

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

fn members() -> Vec<Member> {
    vec![alice(), bob()]
}

fn no_usernames() -> IndexMap<MemberId, String> {
    IndexMap::new()
}

fn usernames(entries: &[(&Member, &str)]) -> IndexMap<MemberId, String> {
    entries
        .iter()
        .map(|(member, name)| (member.id.clone(), name.to_string()))
        .collect()
}

fn share(member: &Member, cents: i64) -> ExpenseShare {
    ExpenseShare {
        member_id: member.id.clone(),
        share_amount: cents,
    }
}

fn expense(
    id: &str,
    description: &str,
    amount: i64,
    split_type: SplitType,
    created_at: &str,
    shares: Vec<ExpenseShare>,
) -> Expense {
    Expense {
        id: ExpenseId::new(id),
        group_id: GroupId::new("g1"),
        currency: "USD".into(),
        description: description.into(),
        amount,
        payer_id: alice().id,
        split_type,
        created_by: alice().id,
        created_at: at(created_at),
        shares,
        deleted_at: None,
    }
}

fn bob_paid_alice(amount: i64, created_at: &str) -> Settlement {
    Settlement {
        id: SettlementId::new("s1"),
        group_id: GroupId::new("g1"),
        currency: "USD".into(),
        from_member_id: bob().id,
        to_member_id: alice().id,
        amount,
        created_by: bob().id,
        created_at: at(created_at),
        deleted_at: None,
    }
}

fn payment(from: &Member, to: &Member, amount: i64) -> DebtPayment {
    DebtPayment {
        from: from.id.clone(),
        to: to.id.clone(),
        amount,
    }
}

fn payments(entries: Vec<(&str, Vec<DebtPayment>)>) -> IndexMap<String, Vec<DebtPayment>> {
    entries
        .into_iter()
        .map(|(currency, list)| (currency.to_string(), list))
        .collect()
}

fn balances(entries: &[(&Member, i64)]) -> IndexMap<MemberId, i64> {
    entries
        .iter()
        .map(|(member, cents)| (member.id.clone(), *cents))
        .collect()
}

fn table_rows(message: &InputRichMessage) -> Vec<Vec<String>> {
    match blocks_of(message) {
        [RichBlock::Table(table)] => table
            .cells
            .iter()
            .map(|row| row.iter().map(|it| it.text.clone()).collect())
            .collect(),
        other => panic!("expected a single table, got {other:?}"),
    }
}

fn dinner_90_split_evenly() -> Expense {
    expense(
        "e1",
        "dinner",
        9000,
        SplitType::Equal,
        "2026-08-28T00:00:00Z",
        vec![share(&alice(), 4500), share(&bob(), 4500)],
    )
}

#[test]
fn format_amount_renders_two_decimal_places_with_the_currency_code() {
    assert_eq!(format_amount(9000, "USD"), "90.00 USD");
    assert_eq!(format_amount(1250, "EUR"), "12.50 EUR");
}

#[test]
fn mention_name_prefers_a_clickable_username_over_the_display_name_when_one_is_known() {
    assert_eq!(mention_name(&alice(), &usernames(&[(&alice(), "alice_w")])), "@alice_w");
}

#[test]
fn mention_name_falls_back_to_the_escaped_display_name_when_no_username_is_known() {
    assert_eq!(mention_name(&alice(), &no_usernames()), "Alice");
    let script = Member {
        id: MemberId::new("m1"),
        display_name: "<script>".into(),
    };
    assert_eq!(mention_name(&script, &no_usernames()), "&lt;script&gt;");
}

#[test]
fn format_expense_confirmation_names_participants_by_username_once_known_falling_back_per_member_otherwise() {
    assert_eq!(
        format_expense_confirmation(
            &dinner_90_split_evenly(),
            &members(),
            &usernames(&[(&alice(), "alice_w")])
        ),
        "Expense added:\n\n@alice_w paid 90.00 USD for <b>dinner</b>, split equally: @alice_w (45.00), Bob (45.00)"
    );
}

#[test]
fn format_expense_confirmation_names_payer_amount_currency_and_split_type_including_the_payers_own_share() {
    let expense = Expense {
        currency: "EUR".into(),
        ..dinner_90_split_evenly()
    };

    assert_eq!(
        format_expense_confirmation(&expense, &members(), &no_usernames()),
        "Expense added:\n\nAlice paid 90.00 EUR for <b>dinner</b>, split equally: Alice (45.00), Bob (45.00)"
    );
}

#[test]
fn format_expense_confirmation_names_the_split_type_for_exact_and_shares_splits_too() {
    let exact = expense(
        "e1",
        "dinner",
        9000,
        SplitType::Exact,
        "2026-08-28T00:00:00Z",
        vec![share(&alice(), 5000), share(&bob(), 4000)],
    );
    let shares = Expense {
        split_type: SplitType::Shares,
        ..exact.clone()
    };

    assert_eq!(
        format_expense_confirmation(&exact, &members(), &no_usernames()),
        "Expense added:\n\nAlice paid 90.00 USD for <b>dinner</b>, split by exact amounts: Alice (50.00), Bob (40.00)"
    );
    assert_eq!(
        format_expense_confirmation(&shares, &members(), &no_usernames()),
        "Expense added:\n\nAlice paid 90.00 USD for <b>dinner</b>, split by shares: Alice (50.00), Bob (40.00)"
    );
}

#[test]
fn format_expense_confirmation_omits_the_split_clause_entirely_when_the_payer_is_the_only_participant() {
    let expense = expense(
        "e1",
        "solo lunch",
        1200,
        SplitType::Equal,
        "2026-08-28T00:00:00Z",
        vec![share(&alice(), 1200)],
    );

    assert_eq!(
        format_expense_confirmation(&expense, &members(), &no_usernames()),
        "Expense added:\n\nAlice paid 12.00 USD for <b>solo lunch</b>"
    );
}

#[test]
fn format_expense_confirmation_escapes_the_description() {
    let expense = expense(
        "e1",
        "fish & <chips>",
        1200,
        SplitType::Equal,
        "2026-08-28T00:00:00Z",
        vec![share(&alice(), 1200)],
    );

    assert_eq!(
        format_expense_confirmation(&expense, &members(), &no_usernames()),
        "Expense added:\n\nAlice paid 12.00 USD for <b>fish &amp; &lt;chips&gt;</b>"
    );
}

#[test]
#[should_panic(expected = "is missing in the map")]
fn format_expense_confirmation_fails_loudly_if_the_payer_isnt_in_the_members_list() {
    let expense = Expense {
        payer_id: MemberId::new("not-a-member"),
        ..dinner_90_split_evenly()
    };

    format_expense_confirmation(&expense, &members(), &no_usernames());
}

#[test]
fn build_expense_list_message_shows_a_short_id_date_and_per_person_share_breakdown_for_an_equal_split() {
    let expense = Expense {
        id: ExpenseId::new("abcdef1234567890"),
        created_at: at("2026-08-28T14:30:00Z"),
        ..dinner_90_split_evenly()
    };

    assert_eq!(
        build_expense_list_message(&[expense], &members(), &no_usernames()),
        InputRichMessage::table(
            vec![
                vec![
                    RichBlockTableCell::header("Expense"),
                    RichBlockTableCell::header("Split")
                ],
                vec![
                    RichBlockTableCell::new("dinner\n90.00 USD · paid by Alice\nabcdef12 · 2026-08-28"),
                    RichBlockTableCell::new("equally:\nAlice 45.00 USD\nBob 45.00 USD"),
                ],
            ],
            Some("Last 10 expenses:"),
        )
    );
}

#[test]
fn build_expense_list_message_shows_the_real_per_person_amounts_for_an_exact_split_not_an_equal_guess() {
    let expense = expense(
        "abcdef1234567890",
        "rent",
        9000,
        SplitType::Exact,
        "2026-08-28T00:00:00Z",
        vec![share(&alice(), 5000), share(&bob(), 4000)],
    );

    assert_eq!(
        table_rows(&build_expense_list_message(&[expense], &members(), &no_usernames()))[1],
        vec![
            "rent\n90.00 USD · paid by Alice\nabcdef12 · 2026-08-28",
            "by exact amounts:\nAlice 50.00 USD\nBob 40.00 USD"
        ]
    );
}

#[test]
fn build_expense_list_message_shows_the_real_per_person_amounts_for_a_shares_split() {
    let expense = expense(
        "abcdef1234567890",
        "groceries",
        9000,
        SplitType::Shares,
        "2026-08-28T00:00:00Z",
        vec![share(&alice(), 6000), share(&bob(), 3000)],
    );

    assert_eq!(
        table_rows(&build_expense_list_message(&[expense], &members(), &no_usernames()))[1],
        vec![
            "groceries\n90.00 USD · paid by Alice\nabcdef12 · 2026-08-28",
            "by shares:\nAlice 60.00 USD\nBob 30.00 USD"
        ]
    );
}

#[test]
fn build_expense_list_message_explains_theres_nothing_yet() {
    assert_eq!(
        build_expense_list_message(&[], &members(), &no_usernames()),
        InputRichMessage::paragraph("No expenses yet — use /split to log one.")
    );
}

#[test]
fn build_settlement_list_message_shows_the_date_payer_payee_and_amount_of_each_settlement() {
    assert_eq!(
        build_settlement_list_message(
            &[bob_paid_alice(3000, "2026-08-28T00:00:00Z")],
            &members(),
            &no_usernames()
        ),
        InputRichMessage::table(
            vec![
                vec![
                    RichBlockTableCell::header("Date"),
                    RichBlockTableCell::header("From"),
                    RichBlockTableCell::header("To"),
                    RichBlockTableCell::header("Amount"),
                ],
                vec![
                    RichBlockTableCell::new("2026-08-28"),
                    RichBlockTableCell::new("Bob"),
                    RichBlockTableCell::new("Alice"),
                    RichBlockTableCell::new("30.00 USD"),
                ],
            ],
            Some("Last 10 settlements:"),
        )
    );
}

#[test]
fn build_settlement_list_message_names_members_by_username_once_known() {
    let message = build_settlement_list_message(
        &[bob_paid_alice(3000, "2026-08-28T00:00:00Z")],
        &members(),
        &usernames(&[(&bob(), "bobby")]),
    );

    assert_eq!(
        table_rows(&message)[1],
        vec!["2026-08-28", "@bobby", "Alice", "30.00 USD"]
    );
}

#[test]
fn build_settlement_list_message_explains_theres_nothing_yet() {
    assert_eq!(
        build_settlement_list_message(&[], &members(), &no_usernames()),
        InputRichMessage::paragraph("No settlements recorded yet — use /settle to log one.")
    );
}

#[test]
fn format_balances_phrases_payments_relative_to_the_viewer() {
    let payments = payments(vec![("USD", vec![payment(&bob(), &alice(), 3000)])]);

    assert_eq!(
        format_balances(&payments, &members(), &alice().id, &no_usernames()),
        "Balances:\n\nBob owes you 30.00 USD"
    );
    assert_eq!(
        format_balances(&payments, &members(), &bob().id, &no_usernames()),
        "Balances:\n\nYou owe Alice 30.00 USD"
    );
}

#[test]
fn format_balances_names_a_member_by_username_once_one_is_known() {
    let payments = payments(vec![("USD", vec![payment(&bob(), &alice(), 3000)])]);

    assert_eq!(
        format_balances(&payments, &members(), &alice().id, &usernames(&[(&bob(), "bobby")])),
        "Balances:\n\n@bobby owes you 30.00 USD"
    );
}

#[test]
fn format_balances_says_everyones_settled_up_when_theres_nothing_relevant() {
    assert_eq!(
        format_balances(&IndexMap::new(), &members(), &alice().id, &no_usernames()),
        "You're all settled up!"
    );
}

#[test]
fn format_balances_lists_every_currency_the_viewer_has_a_stake_in_skipping_any_that_are_settled_up() {
    let payments = payments(vec![
        ("USD", vec![payment(&bob(), &alice(), 3000)]),
        ("EUR", vec![]),
        ("GBP", vec![payment(&alice(), &bob(), 2000)]),
    ]);

    assert_eq!(
        format_balances(&payments, &members(), &alice().id, &no_usernames()),
        "Balances:\n\nYou owe Bob 20.00 GBP\nBob owes you 30.00 USD"
    );
}

#[test]
#[should_panic(expected = "is missing in the map")]
fn format_balances_fails_loudly_if_a_payment_references_a_member_outside_the_group() {
    let stranger = Member {
        id: MemberId::new("not-a-member"),
        display_name: "X".into(),
    };
    let payments = payments(vec![("USD", vec![payment(&stranger, &alice(), 3000)])]);

    format_balances(&payments, &members(), &alice().id, &no_usernames());
}

#[test]
fn format_all_balances_says_everyones_settled_up_when_theres_nothing_relevant() {
    assert_eq!(
        format_all_balances(&IndexMap::new(), &members(), &no_usernames()),
        "Everyone's settled up!"
    );
}

#[test]
fn format_settle_suggestions_lists_every_payment() {
    let payments = payments(vec![("USD", vec![payment(&bob(), &alice(), 3000)])]);

    assert_eq!(
        format_settle_suggestions(&payments, &members(), &no_usernames()),
        "Suggested settlements:\n\nBob to pay Alice 30.00 USD"
    );
}

#[test]
fn format_settle_suggestions_names_members_by_username_once_known() {
    let payments = payments(vec![("USD", vec![payment(&bob(), &alice(), 3000)])]);

    assert_eq!(
        format_settle_suggestions(
            &payments,
            &members(),
            &usernames(&[(&bob(), "bobby"), (&alice(), "alice_w")])
        ),
        "Suggested settlements:\n\n@bobby to pay @alice_w 30.00 USD"
    );
}

#[test]
fn format_settle_suggestions_says_everyones_settled_up_when_theres_nothing_to_do() {
    assert_eq!(
        format_settle_suggestions(&IndexMap::new(), &members(), &no_usernames()),
        "Everyone's settled up — nothing to do!"
    );
}

#[test]
fn format_settle_suggestions_lists_every_currency_that_still_needs_a_payment_skipping_settled_ones() {
    let payments = payments(vec![
        ("USD", vec![payment(&bob(), &alice(), 3000)]),
        ("EUR", vec![]),
        ("GBP", vec![payment(&alice(), &bob(), 2000)]),
    ]);

    assert_eq!(
        format_settle_suggestions(&payments, &members(), &no_usernames()),
        "Suggested settlements:\n\nAlice to pay Bob 20.00 GBP\nBob to pay Alice 30.00 USD"
    );
}

#[test]
fn build_history_message_shows_the_actual_pairwise_debt_after_an_expense_and_a_settlement_oldest_first() {
    let dinner = Expense {
        created_at: at("2026-08-27T00:00:00Z"),
        ..dinner_90_split_evenly()
    };
    let events = vec![
        BalanceHistoryEvent::Expense {
            expense: dinner,
            balances_after: balances(&[(&alice(), 4500), (&bob(), -4500)]),
        },
        BalanceHistoryEvent::Settlement {
            settlement: bob_paid_alice(4500, "2026-08-28T00:00:00Z"),
            balances_after: balances(&[(&alice(), 0), (&bob(), 0)]),
        },
    ];

    assert_eq!(
        build_history_message(&events, &members(), &no_usernames()),
        InputRichMessage::table(
            vec![
                vec![
                    RichBlockTableCell::header("Event"),
                    RichBlockTableCell::header("Balances")
                ],
                vec![
                    RichBlockTableCell::new("2026-08-27 · dinner — Alice paid 90.00 USD"),
                    RichBlockTableCell::new("Bob owes Alice 45.00 USD"),
                ],
                vec![
                    RichBlockTableCell::new("2026-08-28 · Bob paid Alice 45.00 USD"),
                    RichBlockTableCell::new("Everyone's settled up in USD"),
                ],
            ],
            Some("Last 20 events:"),
        )
    );
}

#[test]
fn build_history_message_names_who_owes_whom_even_with_three_or_more_members_not_just_a_net_figure() {
    let carol = Member {
        id: MemberId::new("carol"),
        display_name: "Carol".into(),
    };
    let dinner = expense(
        "e1",
        "dinner",
        9000,
        SplitType::Equal,
        "2026-08-27T00:00:00Z",
        vec![share(&alice(), 3000), share(&bob(), 3000), share(&carol, 3000)],
    );
    let events = vec![BalanceHistoryEvent::Expense {
        expense: dinner,
        balances_after: balances(&[(&alice(), 6000), (&bob(), -3000), (&carol, -3000)]),
    }];

    assert_eq!(
        table_rows(&build_history_message(
            &events,
            &[alice(), bob(), carol],
            &no_usernames()
        ))[1],
        vec![
            "2026-08-27 · dinner — Alice paid 90.00 USD",
            "Bob owes Alice 30.00 USD\nCarol owes Alice 30.00 USD"
        ]
    );
}

#[test]
fn build_history_message_names_members_by_username_once_known() {
    let events = vec![BalanceHistoryEvent::Settlement {
        settlement: bob_paid_alice(4500, "2026-08-28T00:00:00Z"),
        balances_after: balances(&[(&alice(), 4500), (&bob(), -4500)]),
    }];

    assert_eq!(
        table_rows(&build_history_message(
            &events,
            &members(),
            &usernames(&[(&bob(), "bobby")])
        ))[1],
        vec![
            "2026-08-28 · @bobby paid Alice 45.00 USD",
            "@bobby owes Alice 45.00 USD"
        ]
    );
}

#[test]
fn build_history_message_shows_everyones_settled_up_when_a_member_hasnt_been_part_of_any_event_yet() {
    let coffee = expense(
        "e1",
        "coffee",
        500,
        SplitType::Equal,
        "2026-08-27T00:00:00Z",
        vec![share(&alice(), 500)],
    );
    let events = vec![BalanceHistoryEvent::Expense {
        expense: coffee,
        balances_after: balances(&[(&alice(), 0)]),
    }];

    assert_eq!(
        table_rows(&build_history_message(&events, &members(), &no_usernames()))[1],
        vec![
            "2026-08-27 · coffee — Alice paid 5.00 USD",
            "Everyone's settled up in USD"
        ]
    );
}

#[test]
fn build_history_message_explains_theres_nothing_yet() {
    assert_eq!(
        build_history_message(&[], &members(), &no_usernames()),
        InputRichMessage::paragraph("No history yet — use /split or /settle to get started.")
    );
}
