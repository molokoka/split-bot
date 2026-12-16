use split_core::{format_cents, instant_to_string, parse_instant};

#[test]
fn prints_instants_like_java_instant_to_string() {
    let cases = [
        ("2026-12-15T10:00:00Z", "2026-12-15T10:00:00Z"),
        ("2026-12-15T10:00:00.120Z", "2026-12-15T10:00:00.120Z"),
        ("2026-12-15T10:00:00.123400Z", "2026-12-15T10:00:00.123400Z"),
        ("2026-12-12T11:37:26.743020Z", "2026-12-12T11:37:26.743020Z"),
        ("2026-12-15T10:00:00.000000001Z", "2026-12-15T10:00:00.000000001Z"),
        ("2026-12-15T12:00:00+02:00", "2026-12-15T10:00:00Z"),
    ];
    for (input, printed) in cases {
        assert_eq!(instant_to_string(parse_instant(input).unwrap()), printed, "{input}");
    }
}

#[test]
fn rejects_text_that_is_not_an_instant() {
    assert!(parse_instant("yesterday").is_err());
}

#[test]
fn formats_cents_with_two_decimals() {
    assert_eq!(format_cents(9000), "90.00");
    assert_eq!(format_cents(5), "0.05");
    assert_eq!(format_cents(-1250), "-12.50");
    assert_eq!(format_cents(-5), "-0.05");
    assert_eq!(format_cents(0), "0.00");
}
