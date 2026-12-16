// java.math.BigDecimal as the Kotlin bot used it: parsing, error messages, toString and the cents conversion.
use split_core::{Cents, MAX_AMOUNT_CENTS};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Decimal {
    negative: bool,
    // The unscaled magnitude: ASCII digits, no leading zeros, "0" for zero.
    digits: String,
    scale: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NumberFormatError {
    pub message: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum DecimalError {
    #[error("Rounding necessary")]
    RoundingNecessary,
    #[error("Amounts can be at most 1000000000.00.")]
    AboveCap,
}

// The zero of every BMP decimal digit block Character.digit(c, 10) accepts on JDK 17, besides ASCII.
const DIGIT_ZEROS: [u32; 36] = [
    0x0660, 0x06F0, 0x07C0, 0x0966, 0x09E6, 0x0A66, 0x0AE6, 0x0B66, 0x0BE6, 0x0C66, 0x0CE6, 0x0D66, 0x0DE6, 0x0E50,
    0x0ED0, 0x0F20, 0x1040, 0x1090, 0x17E0, 0x1810, 0x1946, 0x19D0, 0x1A80, 0x1A90, 0x1B50, 0x1BB0, 0x1C40, 0x1C50,
    0xA620, 0xA8D0, 0xA900, 0xA9D0, 0xA9F0, 0xAA50, 0xABF0, 0xFF10,
];

fn java_digit(c: char) -> Option<u32> {
    if let Some(value) = c.to_digit(10) {
        return Some(value);
    }
    let code = c as u32;
    DIGIT_ZEROS
        .iter()
        .find(|zero| (**zero..**zero + 10).contains(&code))
        .map(|zero| code - zero)
}

fn error(message: &str) -> NumberFormatError {
    NumberFormatError {
        message: Some(message.to_string()),
    }
}

// The JVM's bare NumberFormatException, thrown when the text ends right after an 'e' or its sign.
fn no_message() -> NumberFormatError {
    NumberFormatError { message: None }
}

fn parse_exponent(rest: &[char]) -> Result<i64, NumberFormatError> {
    let mut rest = rest;
    let negative = match rest.first() {
        None => return Err(no_message()),
        Some('-') => true,
        Some(_) => false,
    };
    if matches!(rest.first(), Some('-' | '+')) {
        rest = &rest[1..];
        if rest.is_empty() {
            return Err(no_message());
        }
    }
    while rest.len() > 10 && java_digit(rest[0]) == Some(0) {
        rest = &rest[1..];
    }
    if rest.len() > 10 {
        return Err(error("Too many nonzero exponent digits."));
    }
    let mut exponent: i64 = 0;
    for c in rest {
        let value = java_digit(*c).ok_or_else(|| error("Not a digit."))?;
        exponent = exponent * 10 + i64::from(value);
    }
    Ok(if negative { -exponent } else { exponent })
}

impl Decimal {
    // new BigDecimal(String), which reads any Unicode decimal digit.
    pub fn parse(text: &str) -> Result<Decimal, NumberFormatError> {
        let chars: Vec<char> = text.chars().collect();
        if chars.is_empty() {
            return Err(no_message());
        }
        let (negative, start) = match chars[0] {
            '-' => (true, 1),
            '+' => (false, 1),
            _ => (false, 0),
        };
        let mut digits = String::new();
        let mut seen_dot = false;
        let mut fraction_digits: i64 = 0;
        let mut exponent: i64 = 0;
        let mut index = start;
        while index < chars.len() {
            let c = chars[index];
            if let Some(value) = java_digit(c) {
                digits.push(char::from_digit(value, 10).expect("a decimal digit"));
                if seen_dot {
                    fraction_digits += 1;
                }
            } else if c == '.' {
                if seen_dot {
                    return Err(error("Character array contains more than one decimal point."));
                }
                seen_dot = true;
            } else if c == 'e' || c == 'E' {
                exponent = parse_exponent(&chars[index + 1..])?;
                if i64::from(exponent as i32) != exponent {
                    return Err(error("Exponent overflow."));
                }
                break;
            } else {
                return Err(error(&format!(
                    "Character {c} is neither a decimal digit number, decimal point, nor \"e\" notation exponential mark."
                )));
            }
            index += 1;
        }
        if digits.is_empty() {
            return Err(error("No digits found."));
        }
        let scale = fraction_digits - exponent;
        if i64::from(scale as i32) != scale {
            return Err(error("Scale out of range."));
        }
        let digits = digits.trim_start_matches('0');
        let digits = if digits.is_empty() {
            "0".to_string()
        } else {
            digits.to_string()
        };
        let negative = negative && digits != "0";
        Ok(Decimal {
            negative,
            digits,
            scale,
        })
    }

    // Kotlin's String.toBigDecimalOrNull, which screens out anything but ASCII digits first.
    pub fn parse_ascii(text: &str) -> Option<Decimal> {
        if !text.is_ascii() {
            return None;
        }
        Decimal::parse(text).ok()
    }

    pub fn signum(&self) -> i32 {
        if self.digits == "0" {
            0
        } else if self.negative {
            -1
        } else {
            1
        }
    }

    pub fn scale(&self) -> i64 {
        self.scale
    }

    // setScale(2, RoundingMode.UNNECESSARY).movePointRight(2) as storage's toCents did, capped at MAX_AMOUNT_CENTS.
    pub fn to_cents(&self) -> Result<Cents, DecimalError> {
        if self.digits == "0" {
            return Ok(0);
        }
        let magnitude_digits = if self.scale > 2 {
            let dropped = usize::try_from(self.scale - 2).map_err(|_| DecimalError::AboveCap)?;
            if dropped >= self.digits.len() || !self.digits[self.digits.len() - dropped..].bytes().all(|b| b == b'0') {
                return Err(DecimalError::RoundingNecessary);
            }
            &self.digits[..self.digits.len() - dropped]
        } else {
            &self.digits
        };
        let mut magnitude: Cents = 0;
        for b in magnitude_digits.bytes() {
            magnitude = magnitude
                .checked_mul(10)
                .and_then(|it| it.checked_add(Cents::from(b - b'0')))
                .ok_or(DecimalError::AboveCap)?;
        }
        if self.scale < 2 {
            let shift = u32::try_from(2 - self.scale).map_err(|_| DecimalError::AboveCap)?;
            magnitude = 10i64
                .checked_pow(shift)
                .and_then(|factor| magnitude.checked_mul(factor))
                .ok_or(DecimalError::AboveCap)?;
        }
        if magnitude > MAX_AMOUNT_CENTS {
            return Err(DecimalError::AboveCap);
        }
        Ok(if self.negative { -magnitude } else { magnitude })
    }

    pub fn is_above_cap(&self) -> bool {
        self.to_cents() == Err(DecimalError::AboveCap)
    }

    // BigDecimal.toString: plain unless the exponent is positive or the value is below 1E-6.
    pub fn to_java_string(&self) -> String {
        let sign = if self.negative { "-" } else { "" };
        if self.scale == 0 {
            return format!("{sign}{}", self.digits);
        }
        let length = self.digits.len() as i64;
        let adjusted = -self.scale + (length - 1);
        if self.scale > 0 && adjusted >= -6 {
            let padding = self.scale - length;
            if padding >= 0 {
                return format!("{sign}0.{}{}", "0".repeat(padding as usize), self.digits);
            }
            let point = (length - self.scale) as usize;
            return format!("{sign}{}.{}", &self.digits[..point], &self.digits[point..]);
        }
        let (first, rest) = self.digits.split_at(1);
        let mantissa = if rest.is_empty() {
            first.to_string()
        } else {
            format!("{first}.{rest}")
        };
        let exponent_sign = if adjusted >= 0 { "+" } else { "" };
        format!("{sign}{mantissa}E{exponent_sign}{adjusted}")
    }
}
