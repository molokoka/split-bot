use split_telegram::learn::daily::daily_hour;
use split_telegram::learn::owner::owner_id;

#[test]
fn the_owner_setting_is_off_an_account_or_an_error() {
    let read = |value: Option<&str>| {
        owner_id(|name| {
            assert_eq!(name, "TELEGRAM_OWNER_ID");
            value.map(str::to_string)
        })
        .map_err(|e| e.to_string())
    };

    for off in [None, Some(""), Some("  ")] {
        assert_eq!(read(off), Ok(None), "{off:?}");
    }
    assert_eq!(read(Some("1")), Ok(Some(1)));
    assert_eq!(read(Some("7123456789")), Ok(Some(7_123_456_789)));
    for wrong in ["0", "-5", "+5", "@me", "1.5", "99999999999999999999"] {
        let error = read(Some(wrong)).expect_err(wrong);
        assert!(error.contains("TELEGRAM_OWNER_ID"), "{wrong}: {error}");
    }
}

#[test]
fn the_daily_hour_is_a_utc_hour() {
    let read = |value: Option<&str>| {
        daily_hour(|name| {
            assert_eq!(name, "LEARN_DAILY_HOUR");
            value.map(str::to_string)
        })
        .map_err(|e| e.to_string())
    };

    for default in [None, Some(""), Some("  ")] {
        assert_eq!(read(default), Ok(7), "{default:?}");
    }
    for (text, hour) in [("0", 0), ("7", 7), ("23", 23)] {
        assert_eq!(read(Some(text)), Ok(hour));
    }
    for wrong in ["-1", "24", "7:30", "+7", "300"] {
        let error = read(Some(wrong)).expect_err(wrong);
        assert!(error.contains("LEARN_DAILY_HOUR"), "{wrong}: {error}");
    }
}
