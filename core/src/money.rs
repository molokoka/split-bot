pub type Cents = i64;

pub const MAX_AMOUNT_CENTS: Cents = 100_000_000_000;

pub fn format_cents(cents: Cents) -> String {
    let sign = if cents < 0 { "-" } else { "" };
    let magnitude = cents.unsigned_abs();
    format!("{sign}{}.{:02}", magnitude / 100, magnitude % 100)
}
