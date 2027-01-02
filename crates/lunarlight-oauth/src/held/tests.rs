use lunarlight_http::{Headers, Response};
use lunarlight_testkit::StoppedClock;

use super::*;

fn at(seconds: i64) -> StoppedClock {
    StoppedClock::at(Timestamp::from_second(seconds).unwrap())
}

fn token(expires_in: Option<u64>) -> Token {
    let lasts = expires_in.map_or(String::new(), |seconds| {
        format!(r#","expires_in":{seconds}"#)
    });
    Token::read(Response::new(
        200,
        Headers::new(),
        format!(r#"{{"access_token":"minted"{lasts}}}"#),
    ))
    .unwrap()
}

#[test]
fn a_held_token_is_sent_until_its_margin_before_its_end_and_never_after() {
    let held = Held::new();
    assert_eq!(held.current(&at(0)), None);
    assert!(held.keep(&token(Some(3600)), &at(0)));
    let until = 3600 - 300;
    assert_eq!(
        held.current(&at(until - 1))
            .map(|token| token.expose().clone()),
        Some("minted".to_owned())
    );
    assert_eq!(held.current(&at(until)), None);
    assert_eq!(held.current(&at(until + 1)), None);
}

#[test]
fn a_token_that_lasts_no_longer_than_the_margin_or_does_not_say_is_not_held() {
    let held = Held::new();
    assert!(held.keep(&token(Some(3600)), &at(0)));
    for lasts in [Some(300), Some(10), Some(0), None] {
        assert!(!held.keep(&token(lasts), &at(0)), "{lasts:?}");
        assert_eq!(held.current(&at(0)), None, "{lasts:?}");
    }
    assert!(held.keep(&token(Some(301)), &at(0)));
    assert!(held.current(&at(0)).is_some());
    assert_eq!(held.current(&at(1)), None);
}

#[test]
fn a_token_is_held_at_most_its_longest() {
    let held = Held::new()
        .longest(Duration::from_secs(600))
        .margin(Duration::from_secs(60));
    assert!(held.keep(&token(Some(86_400)), &at(1_000)));
    assert!(held.current(&at(1_539)).is_some());
    assert_eq!(held.current(&at(1_540)), None);
    let default = Held::default();
    assert!(default.keep(&token(Some(u64::MAX)), &at(0)));
    assert!(default.current(&at(3_299)).is_some());
    assert_eq!(default.current(&at(3_300)), None);
}

#[test]
fn a_token_whose_end_is_past_the_last_instant_is_not_held() {
    let held = Held::new().longest(Duration::from_secs(u64::MAX));
    let late = StoppedClock::at(Timestamp::MAX);
    assert!(!held.keep(&token(Some(u64::MAX)), &late));
    assert!(!held.keep(&token(Some(10_000)), &late));
}

#[test]
fn a_forgotten_token_is_asked_for_again() {
    let held = Held::new().margin(Duration::ZERO);
    assert!(held.keep(&token(Some(1)), &at(0)));
    assert!(held.current(&at(0)).is_some());
    held.forget();
    assert_eq!(held.current(&at(0)), None);
}

#[test]
fn a_held_token_is_shown_as_its_redaction() {
    let held = Held::new();
    held.keep(&token(Some(3600)), &at(0));
    let shown = format!("{held:?}");
    assert!(!shown.contains("minted"), "{shown}");
}

#[test]
fn a_token_the_caller_read_is_held_until_the_instant_it_names() {
    let held = Held::new().margin(Duration::from_secs(600));
    held.keep_until(
        Secret::new("read".to_owned()),
        Timestamp::from_second(100).unwrap(),
    );
    assert_eq!(
        held.current(&at(99)).map(|token| token.expose().clone()),
        Some("read".to_owned())
    );
    assert_eq!(held.current(&at(100)), None);
    held.keep_until(
        Secret::new("ended".to_owned()),
        Timestamp::from_second(0).unwrap(),
    );
    assert_eq!(held.current(&at(0)), None);
    assert_eq!(
        held.current(&at(-1)).map(|token| token.expose().clone()),
        Some("ended".to_owned())
    );
    held.forget();
    assert_eq!(held.current(&at(-1)), None);
}

#[test]
fn a_held_token_is_current_at_an_instant_given_as_at_a_clock_s() {
    let instant = |seconds| Timestamp::from_second(seconds).unwrap();
    let held = Held::new();
    assert_eq!(held.current_at(instant(0)), None);
    assert!(held.keep(&token(Some(3600)), &at(0)));
    for seconds in [-1, 0, 3_299, 3_300, 3_301] {
        let given = held.current_at(instant(seconds));
        assert_eq!(given, held.current(&at(seconds)), "{seconds}");
    }
    assert_eq!(
        held.current_at(instant(3_299))
            .map(|token| token.expose().clone()),
        Some("minted".to_owned())
    );
    assert_eq!(held.current_at(instant(3_300)), None);
    held.keep_until(Secret::new("read".to_owned()), instant(100));
    assert!(held.current_at(instant(99)).is_some());
    assert_eq!(held.current_at(instant(100)), None);
    assert!(held.current_at(Timestamp::MIN).is_some());
    assert_eq!(held.current_at(Timestamp::MAX), None);
}
