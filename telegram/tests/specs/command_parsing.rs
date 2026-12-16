use split_core::SplitType;
use split_telegram::decimal::Decimal;
use split_telegram::parsing::{
    PartialSplitArgs, SettleArgs, extract_mentions, parse_command, parse_settle_args, parse_split_args,
};

fn dec(text: &str) -> Decimal {
    Decimal::parse(text).unwrap()
}

fn args(
    hint: Option<SplitType>,
    amount: Option<&str>,
    currency: &str,
    description: Option<&str>,
    mentions: &[&str],
    exact: Option<&[&str]>,
) -> PartialSplitArgs {
    PartialSplitArgs {
        split_type_hint: hint,
        amount: amount.map(dec),
        currency: currency.to_string(),
        description: description.map(str::to_string),
        mention_usernames: mentions.iter().map(|it| it.to_string()).collect(),
        exact_amounts: exact.map(|it| it.iter().map(|text| dec(text)).collect()),
    }
}

#[test]
fn parses_a_bare_command_with_no_args() {
    assert_eq!(parse_command("/help"), ("help".to_string(), String::new()));
}

#[test]
fn parses_a_command_with_args() {
    assert_eq!(
        parse_command("/split 90 dinner @alice"),
        ("split".to_string(), "90 dinner @alice".to_string())
    );
}

#[test]
fn strips_a_bot_name_suffix_like_split_at_mybot() {
    assert_eq!(
        parse_command("/split@mybot 90 dinner"),
        ("split".to_string(), "90 dinner".to_string())
    );
}

#[test]
fn lowercases_the_command_name() {
    assert_eq!(
        parse_command("/ADD 90 dinner"),
        ("add".to_string(), "90 dinner".to_string())
    );
}

#[test]
fn extracts_multiple_mentions() {
    assert_eq!(
        extract_mentions("split with @alice_w and @bob99"),
        vec!["alice_w", "bob99"]
    );
}

#[test]
fn returns_no_mentions_when_there_are_none() {
    assert!(extract_mentions("just a plain description").is_empty());
}

#[test]
fn parse_split_args_with_no_currency_uses_the_group_default() {
    assert_eq!(
        parse_split_args("90 dinner @alice @bobby", "USD"),
        Ok(args(None, Some("90"), "USD", Some("dinner"), &["alice", "bobby"], None))
    );
}

#[test]
fn parse_split_args_with_an_explicit_currency_overrides_the_default() {
    assert_eq!(
        parse_split_args("90 EUR dinner @alice", "USD"),
        Ok(args(None, Some("90"), "EUR", Some("dinner"), &["alice"], None))
    );
}

#[test]
fn parse_split_args_keeps_a_multi_word_description_that_isnt_a_currency_code() {
    assert_eq!(
        parse_split_args("90 Fancy Dinner Party @alice", "USD"),
        Ok(args(
            None,
            Some("90"),
            "USD",
            Some("Fancy Dinner Party"),
            &["alice"],
            None
        ))
    );
}

#[test]
fn parse_split_args_leaves_mentions_empty_not_an_error_when_none_are_given() {
    assert_eq!(
        parse_split_args("90 dinner", "USD"),
        Ok(args(None, Some("90"), "USD", Some("dinner"), &[], None))
    );
}

#[test]
fn parse_split_args_leaves_amount_and_description_none_when_the_args_are_empty() {
    assert_eq!(
        parse_split_args("", "USD"),
        Ok(args(None, None, "USD", None, &[], None))
    );
}

#[test]
fn parse_split_args_treats_non_numeric_leading_text_as_the_description_not_an_amount() {
    assert_eq!(
        parse_split_args("dinner @alice", "USD"),
        Ok(args(None, None, "USD", Some("dinner"), &["alice"], None))
    );
}

#[test]
fn parse_split_args_recognizes_a_leading_equal_keyword() {
    assert_eq!(
        parse_split_args("equal 90 dinner @alice @bobby", "USD"),
        Ok(args(
            Some(SplitType::Equal),
            Some("90"),
            "USD",
            Some("dinner"),
            &["alice", "bobby"],
            None
        ))
    );
}

#[test]
fn parse_split_args_recognizes_a_leading_exact_keyword() {
    assert_eq!(
        parse_split_args("exact 90 dinner @alice @bobby", "USD"),
        Ok(args(
            Some(SplitType::Exact),
            Some("90"),
            "USD",
            Some("dinner"),
            &["alice", "bobby"],
            None
        ))
    );
}

#[test]
fn parse_split_args_extracts_an_amount_typed_right_after_each_mention() {
    assert_eq!(
        parse_split_args("90 dinner @alice 50 @bobby 40", "USD"),
        Ok(args(
            None,
            Some("90"),
            "USD",
            Some("dinner"),
            &["alice", "bobby"],
            Some(&["50", "40"])
        ))
    );
}

#[test]
fn parse_split_args_rejects_giving_some_mentions_an_amount_but_not_others() {
    assert_eq!(
        parse_split_args("90 dinner @alice 50 @bobby", "USD"),
        Err(
            "Give every mentioned person an amount, or none — not a mix, e.g. <code>@alice 50 @bob 40</code>"
                .to_string()
        )
    );
}

#[test]
fn parse_split_args_rejects_the_equal_keyword_combined_with_per_mention_amounts() {
    assert_eq!(
        parse_split_args("equal 90 dinner @alice 50 @bobby 40", "USD"),
        Err("You said <code>equal</code> but gave specific amounts — did you mean <code>exact</code>?".to_string())
    );
}

#[test]
fn parse_split_args_rejects_a_non_positive_per_mention_amount() {
    assert_eq!(
        parse_split_args("90 dinner @alice 0 @bobby 90", "USD"),
        Err(
            "Amounts must be positive with at most 2 decimal places, e.g. <code>50</code> or <code>42.50</code>."
                .to_string()
        )
    );
}

#[test]
fn parse_split_args_rejects_a_per_mention_amount_with_more_than_two_decimals() {
    assert!(parse_split_args("90 dinner @alice 1.234", "USD").is_err());
}

#[test]
fn parse_split_args_keeps_an_amount_typed_with_more_than_two_decimals_for_later() {
    assert_eq!(
        parse_split_args("12.345 dinner", "USD"),
        Ok(args(None, Some("12.345"), "USD", Some("dinner"), &[], None))
    );
}

#[test]
fn parse_split_args_reads_a_non_positive_leading_number_as_the_description() {
    assert_eq!(
        parse_split_args("0 dinner", "USD"),
        Ok(args(None, None, "USD", Some("0 dinner"), &[], None))
    );
}

#[test]
fn parse_settle_args_parses_a_mention_and_an_amount() {
    assert_eq!(
        parse_settle_args("@bobby 20"),
        Ok(SettleArgs {
            counterparty_username: "bobby".into(),
            amount: dec("20")
        })
    );
}

#[test]
fn parse_settle_args_rejects_zero_mentions() {
    assert_eq!(
        parse_settle_args("20"),
        Err(Some("Usage: /settle <code>@person</code> <code>amount</code>".into()))
    );
}

#[test]
fn parse_settle_args_rejects_more_than_one_mention() {
    assert_eq!(
        parse_settle_args("@bobby @carol 20"),
        Err(Some("Usage: /settle <code>@person</code> <code>amount</code>".into()))
    );
}

#[test]
fn parse_settle_args_rejects_a_mention_with_no_amount() {
    assert_eq!(
        parse_settle_args("@bobby"),
        Err(Some("Usage: /settle <code>@person</code> <code>amount</code>".into()))
    );
}

#[test]
fn parse_settle_args_reports_a_non_number_the_way_java_does() {
    assert_eq!(
        parse_settle_args("@bobby 20 dollars"),
        Err(Some(
            "Character   is neither a decimal digit number, decimal point, nor \"e\" notation exponential mark.".into()
        ))
    );
    assert_eq!(parse_settle_args("@bobby 1e"), Err(None));
}
