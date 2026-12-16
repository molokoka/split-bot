use time::format_description::well_known::Rfc3339;
use time::{OffsetDateTime, UtcOffset};

#[derive(Debug, thiserror::Error)]
#[error("not an instant: {0}")]
pub struct InstantParseError(String);

// Java's Instant.toString: seconds always shown, the fraction in groups of 3 digits and dropped when zero.
pub fn instant_to_string(instant: OffsetDateTime) -> String {
    let utc = instant.to_offset(UtcOffset::UTC);
    let base = format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}",
        utc.year(),
        u8::from(utc.month()),
        utc.day(),
        utc.hour(),
        utc.minute(),
        utc.second()
    );
    let nanos = utc.nanosecond();
    let fraction = if nanos == 0 {
        String::new()
    } else if nanos.is_multiple_of(1_000_000) {
        format!(".{:03}", nanos / 1_000_000)
    } else if nanos.is_multiple_of(1_000) {
        format!(".{:06}", nanos / 1_000)
    } else {
        format!(".{nanos:09}")
    };
    format!("{base}{fraction}Z")
}

pub fn parse_instant(text: &str) -> Result<OffsetDateTime, InstantParseError> {
    OffsetDateTime::parse(text, &Rfc3339)
        .map(|it| it.to_offset(UtcOffset::UTC))
        .map_err(|_| InstantParseError(text.to_string()))
}

// Microseconds, like the JVM's system clock on Linux.
pub fn now_utc() -> OffsetDateTime {
    let now = OffsetDateTime::now_utc();
    now.replace_nanosecond(now.nanosecond() / 1_000 * 1_000).unwrap_or(now)
}
