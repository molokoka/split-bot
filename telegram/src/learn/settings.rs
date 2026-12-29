use std::str::FromStr;

use crate::text::kt_is_blank;
use crate::{BotError, BotResult};

const DEFAULT_DAILY_HOUR: u8 = 7;

pub fn owner_id(getenv: impl Fn(&str) -> Option<String>) -> BotResult<Option<i64>> {
    whole_number(getenv, "TELEGRAM_OWNER_ID", "a positive whole number", |id| *id > 0)
}

pub fn daily_hour(getenv: impl Fn(&str) -> Option<String>) -> BotResult<u8> {
    let hour = whole_number(getenv, "LEARN_DAILY_HOUR", "an hour from 0 to 23", |hour| *hour < 24)?;
    Ok(hour.unwrap_or(DEFAULT_DAILY_HOUR))
}

fn whole_number<T: FromStr>(
    getenv: impl Fn(&str) -> Option<String>,
    variable: &str,
    expected: &str,
    is_allowed: impl Fn(&T) -> bool,
) -> BotResult<Option<T>> {
    let Some(value) = getenv(variable).filter(|it| !kt_is_blank(it)) else {
        return Ok(None);
    };
    value
        .parse()
        .ok()
        .filter(|number| value.bytes().all(|it| it.is_ascii_digit()) && is_allowed(number))
        .map(Some)
        .ok_or_else(|| BotError::Invalid(format!("{variable} must be {expected}, not {value:?}")))
}
