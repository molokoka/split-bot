// Expected values were captured from java.math.BigDecimal on JDK 17, the runtime the Kotlin bot used.
use split_telegram::decimal::{Decimal, DecimalError};

fn java(text: &str) -> String {
    Decimal::parse(text).unwrap().to_java_string()
}

fn nfe(text: &str) -> Option<String> {
    Decimal::parse(text).unwrap_err().message
}

#[test]
fn renders_like_java_big_decimal_to_string() {
    let cases = [
        ("1e3", "1E+3"),
        ("1E-3", "0.001"),
        ("-0", "0"),
        ("0.000", "0.000"),
        ("0e5", "0E+5"),
        ("-5", "-5"),
        ("12.345", "12.345"),
        ("1e10", "1E+10"),
        ("1e-7", "1E-7"),
        ("0.0000001", "1E-7"),
        ("123456789012345678901234567890", "123456789012345678901234567890"),
        ("+5", "5"),
        (".5", "0.5"),
        ("5.", "5"),
        ("1.e5", "1E+5"),
        ("00012.3400", "12.3400"),
        ("1e0010", "1E+10"),
        ("1e00000000001", "1E+1"),
        ("-0.00", "0.00"),
        ("0E-7", "0E-7"),
        ("1e-6", "0.000001"),
        ("123e-9", "1.23E-7"),
        ("1e+2147483647", "1E+2147483647"),
        ("٣.٥", "3.5"),
        ("１２", "12"),
        ("1e٣", "1E+3"),
    ];
    for (input, expected) in cases {
        assert_eq!(java(input), expected, "BigDecimal(\"{input}\")");
    }
}

#[test]
fn reports_the_same_number_format_errors_as_java() {
    let neither = |c: char| {
        Some(format!(
            "Character {c} is neither a decimal digit number, decimal point, nor \"e\" notation exponential mark."
        ))
    };
    let cases: Vec<(&str, Option<String>)> = vec![
        ("abc", neither('a')),
        ("", None),
        ("-", Some("No digits found.".into())),
        (
            "1.2.3",
            Some("Character array contains more than one decimal point.".into()),
        ),
        ("1e", None),
        ("1e+", None),
        ("e5", Some("No digits found.".into())),
        ("e", None),
        ("--5", neither('-')),
        ("5-", neither('-')),
        ("1,5", neither(',')),
        (".", Some("No digits found.".into())),
        ("5 ", neither(' ')),
        ("NaN", neither('N')),
        ("1e999999999999", Some("Too many nonzero exponent digits.".into())),
        ("1e2147483648", Some("Exponent overflow.".into())),
        ("1e-2147483648", Some("Scale out of range.".into())),
        ("1e5x", Some("Not a digit.".into())),
        ("5e+-3", Some("Not a digit.".into())),
        ("1.5e", None),
        (".e5", Some("No digits found.".into())),
    ];
    for (input, expected) in cases {
        assert_eq!(nfe(input), expected, "BigDecimal(\"{input}\")");
    }
}

#[test]
fn kotlin_to_big_decimal_or_null_only_accepts_ascii_digits() {
    assert_eq!(Decimal::parse_ascii("٣"), None);
    assert_eq!(Decimal::parse_ascii(" 5"), None);
    assert_eq!(
        Decimal::parse_ascii("1e1").map(|it| it.to_java_string()),
        Some("1E+1".to_string())
    );
}

#[test]
fn equality_includes_the_scale_like_big_decimal_equals() {
    assert_ne!(Decimal::parse("90").unwrap(), Decimal::parse("90.00").unwrap());
    assert_eq!(Decimal::parse("+90").unwrap(), Decimal::parse("90").unwrap());
}

#[test]
fn exposes_sign_and_scale() {
    let d = Decimal::parse("-12.345").unwrap();
    assert_eq!((d.signum(), d.scale()), (-1, 3));
    assert_eq!(Decimal::parse("0.00").unwrap().signum(), 0);
    assert_eq!(Decimal::parse("1e3").unwrap().scale(), -3);
}

#[test]
fn converts_to_cents_only_when_no_rounding_is_needed() {
    assert_eq!(Decimal::parse("90").unwrap().to_cents(), Ok(9000));
    assert_eq!(Decimal::parse("42.5").unwrap().to_cents(), Ok(4250));
    assert_eq!(Decimal::parse("1e1").unwrap().to_cents(), Ok(1000));
    assert_eq!(Decimal::parse("1.2300").unwrap().to_cents(), Ok(123));
    assert_eq!(
        Decimal::parse("12.345").unwrap().to_cents(),
        Err(DecimalError::RoundingNecessary)
    );
}

#[test]
fn converts_an_amount_at_the_cap_and_refuses_one_above_it() {
    assert_eq!(Decimal::parse("1000000000.00").unwrap().to_cents(), Ok(100_000_000_000));
    assert_eq!(
        Decimal::parse("1000000000.01").unwrap().to_cents(),
        Err(DecimalError::AboveCap)
    );
    assert_eq!(Decimal::parse("1e30").unwrap().to_cents(), Err(DecimalError::AboveCap));
    assert_eq!(
        DecimalError::AboveCap.to_string(),
        "Amounts can be at most 1000000000.00."
    );
}
