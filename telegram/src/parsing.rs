use std::sync::LazyLock;

use regex::Regex;
use split_core::SplitType;

use crate::decimal::{Decimal, DecimalError};
use crate::text::{kt_is_blank, kt_trim};

// Java's \s and \d are ASCII-only, unlike the regex crate's defaults.
pub(crate) static MENTION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new("@([a-zA-Z][a-zA-Z0-9_]{4,31})").expect("valid regex"));
static NUMBER_AFTER_MENTION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[ \t\n\x0B\x0C\r]+([0-9]+(?:\.[0-9]+)?)").expect("valid regex"));
static WHITESPACE_RUN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[ \t\n\x0B\x0C\r]+").expect("valid regex"));
static CURRENCY_CODE: LazyLock<Regex> = LazyLock::new(|| Regex::new("^[A-Z]{3}$").expect("valid regex"));

const SETTLE_USAGE: &str = "Usage: /settle <code>@person</code> <code>amount</code>";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PartialSplitArgs {
    pub split_type_hint: Option<SplitType>,
    pub amount: Option<Decimal>,
    pub currency: String,
    pub description: Option<String>,
    pub mention_usernames: Vec<String>,
    pub exact_amounts: Option<Vec<Decimal>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettleArgs {
    pub counterparty_username: String,
    pub amount: Decimal,
}

fn substring_before(text: &str, delimiter: char) -> &str {
    text.split_once(delimiter).map_or(text, |(before, _)| before)
}

fn substring_after(text: &str, delimiter: char) -> &str {
    text.split_once(delimiter).map_or("", |(_, after)| after)
}

fn if_not_blank(text: &str) -> Option<String> {
    (!kt_is_blank(text)).then(|| text.to_string())
}

pub fn parse_command(text: &str) -> (String, String) {
    let trimmed = kt_trim(text);
    let (raw_command, args) = match trimmed.split_once(' ') {
        Some((command, args)) => (command, kt_trim(args)),
        None => (trimmed, ""),
    };
    let command = substring_before(raw_command.strip_prefix('/').unwrap_or(raw_command), '@').to_lowercase();
    (command, args.to_string())
}

pub fn extract_mentions(text: &str) -> Vec<String> {
    MENTION.captures_iter(text).map(|it| it[1].to_string()).collect()
}

pub fn parse_split_args(args: &str, default_currency: &str) -> Result<PartialSplitArgs, String> {
    let trimmed_args = kt_trim(args);
    let split_type_hint = match substring_before(trimmed_args, ' ').to_lowercase().as_str() {
        "equal" => Some(SplitType::Equal),
        "exact" => Some(SplitType::Exact),
        _ => None,
    };
    let remaining = if split_type_hint.is_some() {
        kt_trim(substring_after(trimmed_args, ' '))
    } else {
        trimmed_args
    };

    let mut mention_usernames = Vec::new();
    let mut exact_amount_texts: Vec<Option<&str>> = Vec::new();
    let mut without_mentions = String::new();
    let mut cursor = 0;
    for mention in MENTION.captures_iter(remaining) {
        let whole = mention.get(0).expect("a match");
        without_mentions.push_str(&remaining[cursor..whole.start()]);
        mention_usernames.push(mention[1].to_string());
        let mut end = whole.end();
        match NUMBER_AFTER_MENTION.captures(&remaining[end..]) {
            Some(number) => {
                exact_amount_texts.push(Some(number.get(1).expect("a group").as_str()));
                end += number.get(0).expect("a match").end();
            }
            None => exact_amount_texts.push(None),
        }
        cursor = end;
    }
    without_mentions.push_str(&remaining[cursor..]);
    let without_mentions = WHITESPACE_RUN.replace_all(kt_trim(&without_mentions), " ").into_owned();

    let exact_amounts = if exact_amount_texts.iter().all(Option::is_none) {
        None
    } else if exact_amount_texts.iter().all(Option::is_some) {
        let amounts = exact_amount_texts
            .iter()
            .map(|it| Decimal::parse(it.expect("checked above")).expect("the pattern only matches plain decimals"))
            .collect::<Vec<_>>();
        Some(amounts)
    } else {
        return Err(
            "Give every mentioned person an amount, or none — not a mix, e.g. <code>@alice 50 @bob 40</code>"
                .to_string(),
        );
    };
    if let Some(amounts) = &exact_amounts
        && amounts.iter().any(|it| it.signum() <= 0 || it.scale() > 2)
    {
        return Err(
            "Amounts must be positive with at most 2 decimal places, e.g. <code>50</code> or <code>42.50</code>."
                .to_string(),
        );
    }
    if let Some(amounts) = &exact_amounts
        && amounts.iter().any(Decimal::is_above_cap)
    {
        return Err(DecimalError::AboveCap.to_string());
    }
    if split_type_hint == Some(SplitType::Equal) && exact_amounts.is_some() {
        return Err(
            "You said <code>equal</code> but gave specific amounts — did you mean <code>exact</code>?".to_string(),
        );
    }

    let partial = |amount, currency: &str, description| PartialSplitArgs {
        split_type_hint,
        amount,
        currency: currency.to_string(),
        description,
        mention_usernames: mention_usernames.clone(),
        exact_amounts: exact_amounts.clone(),
    };

    if without_mentions.is_empty() {
        return Ok(partial(None, default_currency, None));
    }
    let amount = Decimal::parse_ascii(substring_before(&without_mentions, ' ')).filter(|it| it.signum() > 0);
    let Some(amount) = amount else {
        return Ok(partial(None, default_currency, Some(without_mentions.clone())));
    };
    if amount.is_above_cap() {
        return Err(DecimalError::AboveCap.to_string());
    }
    let after_amount = kt_trim(substring_after(&without_mentions, ' '));
    match after_amount.split_once(' ') {
        Some((code, description)) if CURRENCY_CODE.is_match(code) => {
            Ok(partial(Some(amount), code, if_not_blank(description)))
        }
        _ => Ok(partial(Some(amount), default_currency, if_not_blank(after_amount))),
    }
}

// Err(None) is a NumberFormatException without a message; the caller supplies its own fallback text.
pub fn parse_settle_args(args: &str) -> Result<SettleArgs, Option<String>> {
    let mentions = extract_mentions(args);
    if mentions.len() != 1 {
        return Err(Some(SETTLE_USAGE.to_string()));
    }
    let without_mention = MENTION.replace_all(args, "");
    let without_mention = kt_trim(&without_mention);
    if without_mention.is_empty() {
        return Err(Some(SETTLE_USAGE.to_string()));
    }
    let amount = Decimal::parse(without_mention).map_err(|it| it.message)?;
    Ok(SettleArgs {
        counterparty_username: mentions[0].clone(),
        amount,
    })
}
