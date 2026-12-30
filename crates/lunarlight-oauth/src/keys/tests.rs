use std::pin::pin;
use std::task::Poll;

use lunarlight_http::{Headers, Response, UnansweredKind};
use lunarlight_port::poll_once;
use lunarlight_testkit::{ScriptedHttp, StoppedClock, answered, sendable};

use super::*;

const ISSUER: &str = "https://id.example";
const KEYS: &str = "https://id.example/keys";

/// The public key of RFC 8037, appendix A.2, as a member of a set.
fn ed25519(id: &str, more: &str) -> String {
    let x = "11qYAYKxCrfVS_7TyWQHOg7hcvPapiMlrwIaaPcHURo";
    format!(r#"{{"kty":"OKP","crv":"Ed25519","kid":"{id}","x":"{x}"{more}}}"#)
}

/// The public key of RFC 7515, appendix A.3, as a member of a set.
fn p256(id: &str) -> String {
    let x = "f83OJ3D2xF1Bg8vub9tLe1gHMzV76e8Tus9uPHvRVEU";
    let y = "x_FEzRu9m36HLN_tue659LNpXW6pCyStikYjKIWI5a0";
    format!(r#"{{"kty":"EC","crv":"P-256","kid":"{id}","x":"{x}","y":"{y}"}}"#)
}

fn set(keys: &[String]) -> String {
    format!(r#"{{"keys":[{}]}}"#, keys.join(","))
}

/// An answer that may be kept for `seconds`, of the set `body`.
fn lasting(seconds: u64, body: &str) -> Response {
    let headers = [("Cache-Control", format!("max-age={seconds}"))];
    Response::new(200, Headers::received(headers), body)
}

/// An answer that may be kept for ten minutes, of the key `id` alone.
fn holding(id: &str) -> Response {
    lasting(600, &set(&[ed25519(id, "")]))
}

fn metadata(uri: &str) -> Metadata {
    let document = format!(r#"{{"issuer":"{ISSUER}","jwks_uri":"{uri}"}}"#);
    let response = Response::new(200, Headers::new(), document);
    Metadata::read_allowing_http(&response, ISSUER).unwrap()
}

fn provider() -> ProviderKeys {
    ProviderKeys::new(&metadata(KEYS)).unwrap()
}

/// A provider that answers each of `answers` once, in their order.
fn answering(answers: impl IntoIterator<Item = Response>) -> ScriptedHttp {
    answers
        .into_iter()
        .fold(ScriptedHttp::default(), |http, answer| {
            http.answering(Method::Get, KEYS, answer)
        })
}

/// The ids of the keys `keys` finds for the Ed25519 key `id`, or why none.
fn asked(
    keys: &ProviderKeys,
    http: &ScriptedHttp,
    clock: &StoppedClock,
    id: &str,
) -> Result<Vec<String>, Reason> {
    found(keys, http, clock, (Some(id), Algorithm::Ed25519))
}

fn found(
    keys: &ProviderKeys,
    http: &ScriptedHttp,
    clock: &StoppedClock,
    (id, algorithm): (Option<&str>, Algorithm),
) -> Result<Vec<String>, Reason> {
    answered(sendable(keys.key(http, clock, id, algorithm)))
        .unwrap()
        .map(|set| ids(&set))
        .map_err(|error| error.reason())
}

fn ids(set: &JwkSet) -> Vec<String> {
    set.iter()
        .filter_map(Jwk::id)
        .map(ToOwned::to_owned)
        .collect()
}

/// The ids of a set of the key `id` alone.
fn alone(id: &str) -> Vec<String> {
    vec![id.to_owned()]
}

fn seconds(seconds: u64) -> Duration {
    Duration::from_secs(seconds)
}

#[test]
fn a_set_is_kept_as_long_as_its_answer_says() {
    let (keys, clock) = (provider(), StoppedClock::default());
    let http = answering([holding("one"), holding("one")]);
    assert_eq!(asked(&keys, &http, &clock, "one"), Ok(alone("one")));
    clock.advance(seconds(599));
    assert_eq!(asked(&keys, &http, &clock, "one"), Ok(alone("one")));
    assert_eq!(http.sent().len(), 1);
    clock.advance(seconds(1));
    assert_eq!(asked(&keys, &http, &clock, "one"), Ok(alone("one")));
    assert_eq!(http.sent().len(), 2);
    http.finish().unwrap();
}

#[test]
fn what_an_answer_says_is_held_within_a_least_and_a_most() {
    for (keys, said, lasts) in [
        (provider(), 0, 300),
        (provider().least(seconds(40)), 0, 40),
        (provider(), 90_000, 86_400),
        (provider().most(seconds(400)), 90_000, 400),
        // The most holds where the least is longer.
        (provider().most(seconds(60)), 0, 60),
    ] {
        let clock = StoppedClock::default();
        let body = set(&[ed25519("one", "")]);
        let http = answering([lasting(said, &body), lasting(said, &body)]);
        assert_eq!(asked(&keys, &http, &clock, "one"), Ok(alone("one")));
        clock.advance(seconds(lasts - 1));
        assert_eq!(asked(&keys, &http, &clock, "one"), Ok(alone("one")));
        assert_eq!(http.sent().len(), 1, "{said} for {lasts}");
        clock.advance(seconds(1));
        assert_eq!(asked(&keys, &http, &clock, "one"), Ok(alone("one")));
        assert_eq!(http.sent().len(), 2, "{said} for {lasts}");
        http.finish().unwrap();
    }
}

#[test]
fn a_key_that_is_not_held_is_asked_for_once_more_and_no_sooner_than_the_least_time() {
    let (keys, clock) = (provider(), StoppedClock::default());
    let http = answering([holding("one"), holding("two"), holding("two")]);
    assert_eq!(asked(&keys, &http, &clock, "one"), Ok(alone("one")));
    clock.advance(seconds(29));
    for made_up in ["a", "b", "two"] {
        let refused = asked(&keys, &http, &clock, made_up);
        assert_eq!(refused, Err(Reason::UnknownKey), "{made_up}");
    }
    assert_eq!(http.sent().len(), 1);
    clock.advance(seconds(1));
    assert_eq!(asked(&keys, &http, &clock, "two"), Ok(alone("two")));
    assert_eq!(http.sent().len(), 2);
    // The set is the new one, and the least time is counted from it.
    clock.advance(seconds(29));
    let gone = asked(&keys, &http, &clock, "one");
    assert_eq!(gone, Err(Reason::UnknownKey));
    assert_eq!(http.sent().len(), 2);
    clock.advance(seconds(1));
    let gone = asked(&keys, &http, &clock, "one");
    assert_eq!(gone, Err(Reason::UnknownKey));
    http.finish().unwrap();
}

#[test]
fn the_least_time_between_two_requests_is_the_callers_to_say() {
    let (keys, clock) = (provider().between(seconds(5)), StoppedClock::default());
    let http = answering([holding("one"), holding("two")]);
    asked(&keys, &http, &clock, "one").unwrap();
    clock.advance(seconds(5));
    assert_eq!(asked(&keys, &http, &clock, "two"), Ok(alone("two")));
    http.finish().unwrap();
}

#[test]
fn a_kept_set_is_used_while_no_other_is_had_and_never_past_its_last() {
    let keys = provider().last(seconds(1000));
    let clock = StoppedClock::default();
    let http = answering([holding("one")])
        .failing(Method::Get, KEYS, UnansweredKind::TimedOut)
        .answering(Method::Get, KEYS, Response::new(500, Headers::new(), ""))
        .failing(Method::Get, KEYS, UnansweredKind::TimedOut)
        .answering(Method::Get, KEYS, holding("one"));
    assert_eq!(asked(&keys, &http, &clock, "one"), Ok(alone("one")));
    clock.advance(seconds(600));
    // Due, and the request fails: the kept set answers, and the provider is
    // left alone for the least time.
    assert_eq!(asked(&keys, &http, &clock, "one"), Ok(alone("one")));
    assert_eq!(asked(&keys, &http, &clock, "one"), Ok(alone("one")));
    let unknown = asked(&keys, &http, &clock, "two");
    assert_eq!(unknown, Err(Reason::Unanswered));
    assert_eq!(http.sent().len(), 2);
    clock.advance(seconds(399));
    assert_eq!(asked(&keys, &http, &clock, "one"), Ok(alone("one")));
    assert_eq!(http.sent().len(), 3);
    // Its last: the set is used no more, though the provider was asked a
    // second ago and why it failed is all there is to say.
    clock.advance(seconds(1));
    let past = asked(&keys, &http, &clock, "one");
    assert_eq!(past, Err(Reason::Refused));
    assert_eq!(http.sent().len(), 3);
    clock.advance(seconds(29));
    let past = asked(&keys, &http, &clock, "one");
    assert_eq!(past, Err(Reason::Unanswered));
    clock.advance(seconds(30));
    assert_eq!(asked(&keys, &http, &clock, "one"), Ok(alone("one")));
    http.finish().unwrap();
}

#[test]
fn a_set_past_its_last_is_fetched_again_though_its_answer_said_longer() {
    let (keys, clock) = (provider().last(seconds(60)), StoppedClock::default());
    let http = answering([holding("one"), holding("one")]);
    asked(&keys, &http, &clock, "one").unwrap();
    clock.advance(seconds(60));
    assert_eq!(asked(&keys, &http, &clock, "one"), Ok(alone("one")));
    http.finish().unwrap();
}

#[test]
fn a_provider_that_failed_is_left_alone_for_the_least_time() {
    let (keys, clock) = (provider(), StoppedClock::default());
    let http = ScriptedHttp::default()
        .failing(Method::Get, KEYS, UnansweredKind::Unconnected)
        .answering(Method::Get, KEYS, holding("one"));
    for id in ["one", "two", "one"] {
        let refused = asked(&keys, &http, &clock, id);
        assert_eq!(refused, Err(Reason::Unanswered), "{id}");
    }
    assert_eq!(http.sent().len(), 1);
    clock.advance(seconds(30));
    assert_eq!(asked(&keys, &http, &clock, "one"), Ok(alone("one")));
    http.finish().unwrap();
}

#[test]
fn a_clock_set_back_does_not_keep_a_set_longer() {
    let start = Timestamp::from_second(1_800_000_000).unwrap();
    let (keys, clock) = (provider(), StoppedClock::at(start));
    let http = answering([holding("one"), holding("one")]);
    asked(&keys, &http, &clock, "one").unwrap();
    clock.set(Timestamp::from_second(1_700_000_000).unwrap());
    assert_eq!(asked(&keys, &http, &clock, "one"), Ok(alone("one")));
    assert_eq!(http.sent().len(), 2);
    http.finish().unwrap();
}

#[test]
fn only_a_key_that_fits_the_algorithm_is_given() {
    let keys = provider();
    let clock = StoppedClock::default();
    let body = set(&[
        p256("shared-id"),
        ed25519("shared-id", ""),
        ed25519("sealing", r#","use":"enc""#),
        ed25519("another", r#","alg":"ES256""#),
        r#"{"kty":"OKP","crv":"X25519","kid":"unread","x":"AA"}"#.to_owned(),
    ]);
    let http = answering([lasting(600, &body)]);
    let of = |id, algorithm| found(&keys, &http, &clock, (id, algorithm));
    // Two keys of one id: the one that fits, whichever comes first.
    let answer = answered(keys.key(&http, &clock, Some("shared-id"), Algorithm::Ed25519));
    let given = answer.unwrap().unwrap();
    assert_eq!(given.only().unwrap().kind(), KeyKind::Ed25519);
    assert_eq!(
        of(Some("shared-id"), Algorithm::EcdsaP256Sha256),
        Ok(alone("shared-id"))
    );
    for id in ["sealing", "another", "unread"] {
        let refused = of(Some(id), Algorithm::Ed25519);
        assert_eq!(refused, Err(Reason::UnfitKey), "{id}");
    }
    assert_eq!(
        of(Some("shared-id"), Algorithm::RsaPkcs1Sha256),
        Err(Reason::UnfitKey)
    );
    // None is named, and the set holds several.
    assert_eq!(of(None, Algorithm::Ed25519), Err(Reason::UnfitKey));
    // One that is held and does not fit is asked for no more than one that
    // does.
    clock.advance(seconds(30));
    assert_eq!(
        of(Some("sealing"), Algorithm::Ed25519),
        Err(Reason::UnfitKey)
    );
    // No request was made for any of them but the first.
    http.finish().unwrap();
}

#[test]
fn a_token_that_names_no_key_is_checked_by_the_only_one() {
    let (keys, clock) = (provider(), StoppedClock::default());
    let http = answering([holding("one")]);
    let of = |algorithm| found(&keys, &http, &clock, (None, algorithm));
    assert_eq!(of(Algorithm::Ed25519), Ok(alone("one")));
    assert_eq!(of(Algorithm::EcdsaP256Sha256), Err(Reason::UnfitKey));
    http.finish().unwrap();
}

#[test]
fn an_algorithm_of_a_shared_secret_has_the_provider_asked_nothing() {
    let (keys, clock) = (provider(), StoppedClock::default());
    let http = ScriptedHttp::default();
    let refused = found(&keys, &http, &clock, (Some("one"), Algorithm::HmacSha256));
    assert_eq!(refused, Err(Reason::UnfitKey));
    http.finish().unwrap();
}

#[test]
fn who_comes_while_the_provider_is_asked_waits_and_asks_nothing() {
    let (keys, clock) = (provider(), StoppedClock::default());
    let slow = ScriptedHttp::default().silent(Method::Get, KEYS);
    let http = answering([holding("one")]);
    let mut first = Box::pin(keys.key(&slow, &clock, Some("one"), Algorithm::Ed25519));
    assert!(poll_once(first.as_mut()).is_pending());
    let mut second = pin!(keys.key(&http, &clock, Some("one"), Algorithm::Ed25519));
    let mut third = pin!(keys.key(&http, &clock, Some("one"), Algorithm::Ed25519));
    assert!(poll_once(second.as_mut()).is_pending());
    assert!(poll_once(third.as_mut()).is_pending());
    assert_eq!(http.sent().len(), 0, "one request at a time");
    // The first is dropped, as its request went away, and the next asks at
    // once, since nothing is kept.
    drop(first);
    let Poll::Ready(given) = poll_once(second.as_mut()) else {
        panic!("the turn was left to it");
    };
    assert_eq!(ids(&given.unwrap()), ["one"]);
    let Poll::Ready(given) = poll_once(third.as_mut()) else {
        panic!("the turn was left to it");
    };
    assert_eq!(ids(&given.unwrap()), ["one"]);
    assert_eq!(http.sent().len(), 1, "the third found what the second read");
    http.finish().unwrap();
    slow.finish().unwrap();
}

#[test]
fn a_key_that_is_held_is_given_while_the_provider_is_asked() {
    let (keys, clock) = (provider(), StoppedClock::default());
    let http = answering([holding("one")]);
    asked(&keys, &http, &clock, "one").unwrap();
    clock.advance(seconds(30));
    let slow = ScriptedHttp::default().silent(Method::Get, KEYS);
    let mut stranger = Box::pin(keys.key(&slow, &clock, Some("made-up"), Algorithm::Ed25519));
    assert!(poll_once(stranger.as_mut()).is_pending());
    assert_eq!(asked(&keys, &http, &clock, "one"), Ok(alone("one")));
    // The stranger hangs up. The provider was asked all the same, so the
    // next made-up name does not have it asked again.
    drop(stranger);
    let refused = asked(&keys, &http, &clock, "made-up");
    assert_eq!(refused, Err(Reason::UnknownKey));
    http.finish().unwrap();
    slow.finish().unwrap();
}

#[test]
fn an_answer_is_read_within_its_bounds() {
    let two = set(&[ed25519("one", ""), ed25519("two", "")]);
    let clock = StoppedClock::default();
    let of = |limits, body: &str| {
        let keys = provider().limits(limits);
        let http = answering([lasting(600, body)]);
        let answer = answered(keys.key(&http, &clock, Some("one"), Algorithm::Ed25519));
        http.finish().unwrap();
        answer
            .unwrap()
            .map(|set| ids(&set))
            .map_err(|error| (error.reason(), error.most()))
    };
    let limits = Limits::new();
    assert_eq!(of(limits.bytes(two.len()).keys(2), &two).unwrap(), ["one"]);
    assert_eq!(
        of(limits.bytes(two.len() - 1), &two),
        Err((Reason::TooLarge, Some(two.len() - 1)))
    );
    assert_eq!(of(limits.keys(1), &two), Err((Reason::TooLarge, None)));
    assert_eq!(of(limits, "[]"), Err((Reason::Malformed, None)));
    // More than a token's answer is read of, as a set may be longer.
    let long = format!("{}{two}", " ".repeat(crate::MOST_ANSWER_BYTES));
    assert_eq!(of(limits, &long).unwrap(), ["one"]);
}

#[test]
fn a_status_that_is_no_success_is_its_own_reason() {
    for (status, reason) in [
        (302, Reason::Refused),
        (404, Reason::Refused),
        (429, Reason::RateLimited),
        (503, Reason::Busy),
    ] {
        let body = set(&[ed25519("one", "")]);
        let http = answering([Response::new(status, Headers::new(), body)]);
        let refused = asked(&provider(), &http, &StoppedClock::default(), "one");
        assert_eq!(refused, Err(reason), "{status}");
        http.finish().unwrap();
    }
}

#[test]
fn the_request_is_held_to_the_host_its_metadata_names() {
    let (keys, clock) = (provider(), StoppedClock::default());
    let http = answering([holding("one")]);
    asked(&keys, &http, &clock, "one").unwrap();
    let sent = http.sent();
    let request = sent.first().unwrap();
    assert_eq!(request.method, Method::Get);
    assert_eq!(
        request.headers.get("accept").unwrap().expose().as_str(),
        "application/jwk-set+json, application/json"
    );
    assert_eq!(request.most, Some(256 * 1024));
    let led = |url: &str| request.misdirected_to(&SecretText::plain(url)).is_some();
    assert!(!led("https://id.example/elsewhere"));
    assert!(led("https://evil.example/keys"));
    assert!(led("http://id.example/keys"));
    http.finish().unwrap();
}

#[test]
fn keys_are_of_the_metadata_of_a_checked_issuer_alone() {
    let keys = provider();
    assert_eq!(keys.issuer(), ISSUER);
    assert_eq!(keys.jwks_uri(), KEYS);
    let nowhere = Response::new(200, Headers::new(), format!(r#"{{"issuer":"{ISSUER}"}}"#));
    let nowhere = Metadata::read(&nowhere, ISSUER).unwrap();
    let refused = ProviderKeys::new(&nowhere).unwrap_err();
    assert_eq!(refused.reason(), Reason::Malformed);
    assert_eq!(refused.endpoint(), Some("jwks_uri"));
    for (uri, fault) in [
        ("http://id.example/keys", Fault::Plain),
        ("https://id..example/keys", Fault::Host),
    ] {
        let refused = ProviderKeys::new(&metadata(uri)).unwrap_err();
        assert_eq!(refused.fault(), Some(fault), "{uri}");
        assert_eq!(refused.endpoint(), Some("jwks_uri"), "{uri}");
    }
}

#[test]
fn a_provider_on_this_machine_is_asked_over_http() {
    for uri in ["http://localhost:8080/keys", "http://[::1]:8080/keys"] {
        let keys = ProviderKeys::new(&metadata(uri)).unwrap();
        let http = ScriptedHttp::default().answering(Method::Get, uri, holding("one"));
        let given = asked(&keys, &http, &StoppedClock::default(), "one");
        assert_eq!(given, Ok(alone("one")), "{uri}");
        http.finish().unwrap();
    }
}

#[test]
fn a_tokens_key_is_the_one_its_header_names() {
    let (keys, clock) = (provider(), StoppedClock::default());
    let http = answering([holding("one")]);
    let of = |header: &str| {
        let header = lunarlight_encoding::encode_base64url(header.as_bytes());
        answered(sendable(keys.key_of(
            &http,
            &clock,
            &format!("{header}.e30.AA"),
        )))
        .unwrap()
        .map(|set| ids(&set))
        .map_err(|error| error.reason())
    };
    for header in [
        r#"{"alg":"none","kid":"one"}"#,
        r#"{"kid":"one"}"#,
        r#"{"alg":"EdDSA","kid":"one","crit":["b64"]}"#,
        r#"{"alg":"EdDSA","kid":1}"#,
        "[]",
    ] {
        assert_eq!(of(header), Err(Reason::Malformed), "{header}");
    }
    assert_eq!(http.sent().len(), 0, "nothing was asked for them");
    assert_eq!(of(r#"{"alg":"EdDSA","kid":"one"}"#), Ok(alone("one")));
    assert_eq!(of(r#"{"alg":"EdDSA"}"#), Ok(alone("one")));
    assert_eq!(
        of(r#"{"alg":"EdDSA","kid":"two"}"#),
        Err(Reason::UnknownKey)
    );
    http.finish().unwrap();
}
