use std::collections::HashMap;

use split_telegram::poll::telegram_api_base_url;

#[test]
fn base_url_defaults_to_api_telegram_org_when_unset() {
    assert_eq!(telegram_api_base_url(|_| None), "https://api.telegram.org");
}

#[test]
fn the_base_url_comes_from_telegram_api_base_url_when_set() {
    let env = HashMap::from([("TELEGRAM_API_BASE_URL", "http://fake-telegram:8081")]);
    assert_eq!(
        telegram_api_base_url(|name| env.get(name).map(|it| it.to_string())),
        "http://fake-telegram:8081"
    );
}

#[test]
fn a_blank_telegram_api_base_url_falls_back_to_api_telegram_org() {
    assert_eq!(telegram_api_base_url(|_| Some(" ".into())), "https://api.telegram.org");
}

#[test]
fn a_trailing_slash_on_telegram_api_base_url_is_dropped() {
    assert_eq!(
        telegram_api_base_url(|_| Some("http://fake-telegram:8081/".into())),
        "http://fake-telegram:8081"
    );
}
