use std::pin::pin;
use std::task::Poll;

use lunarlight_http::{Headers, Method, Response, UnansweredKind};
use lunarlight_port::poll_once;
use lunarlight_testkit::{ScriptedHttp, StoppedClock, answered, sendable};

use super::*;

const ISSUER: &str = "https://id.example";
const URL: &str = "https://id.example/.well-known/openid-configuration";

/// The issuer's metadata, naming the token endpoint `token`, that may be
/// kept for `seconds`.
fn lasting(seconds: u64, token: &str) -> Response {
    let headers = [("Cache-Control", format!("max-age={seconds}"))];
    let document = format!(r#"{{"issuer":"{ISSUER}","token_endpoint":"{ISSUER}/{token}"}}"#);
    Response::new(200, Headers::received(headers), document)
}

/// Metadata that may be kept for ten minutes, naming `token`.
fn naming(token: &str) -> Response {
    lasting(600, token)
}

fn kept() -> ProviderMetadata {
    ProviderMetadata::new(WellKnown::OpenIdConfiguration, ISSUER).unwrap()
}

/// An issuer that answers each of `answers` once, in their order.
fn answering(answers: impl IntoIterator<Item = Response>) -> ScriptedHttp {
    answers
        .into_iter()
        .fold(ScriptedHttp::default(), |http, answer| {
            http.answering(Method::Get, URL, answer)
        })
}

/// The token endpoint the metadata `kept` gives names, or why none.
fn asked(
    kept: &ProviderMetadata,
    http: &ScriptedHttp,
    clock: &StoppedClock,
) -> Result<String, Reason> {
    answered(sendable(kept.metadata(http, clock)))
        .unwrap()
        .map(|metadata| metadata.token_endpoint().unwrap().to_owned())
        .map_err(|error| error.reason())
}

fn endpoint(token: &str) -> String {
    format!("{ISSUER}/{token}")
}

fn seconds(seconds: u64) -> Duration {
    Duration::from_secs(seconds)
}

#[test]
fn it_is_fetched_from_where_the_issuer_publishes_it() {
    assert_eq!(kept().url(), URL);
    assert_eq!(kept().issuer(), ISSUER);
    let server =
        ProviderMetadata::new(WellKnown::OAuthAuthorizationServer, "https://id.example/a").unwrap();
    assert_eq!(
        server.url(),
        "https://id.example/.well-known/oauth-authorization-server/a"
    );
    for refused in [
        "http://id.example",
        "https://id.example?a=b",
        "ftp://id.example",
    ] {
        let made = ProviderMetadata::new(WellKnown::OpenIdConfiguration, refused);
        assert_eq!(made.unwrap_err().reason(), Reason::Url, "{refused}");
    }
    let here = ProviderMetadata::new(WellKnown::OpenIdConfiguration, "http://localhost:8080");
    assert!(here.is_ok());
}

#[test]
fn it_is_kept_as_long_as_its_answer_says() {
    let (kept, clock) = (kept(), StoppedClock::default());
    let http = answering([naming("one"), naming("two")]);
    assert_eq!(asked(&kept, &http, &clock), Ok(endpoint("one")));
    clock.advance(seconds(599));
    assert_eq!(asked(&kept, &http, &clock), Ok(endpoint("one")));
    assert_eq!(http.sent().len(), 1);
    clock.advance(seconds(1));
    assert_eq!(asked(&kept, &http, &clock), Ok(endpoint("two")));
    assert_eq!(http.sent().len(), 2);
    http.finish().unwrap();
}

#[test]
fn what_an_answer_says_is_held_within_a_least_and_a_most() {
    for (kept, said, lasts) in [
        (kept(), 0, 300),
        (kept().least(seconds(40)), 0, 40),
        (kept(), 90_000, 86_400),
        (kept().most(seconds(400)), 90_000, 400),
        // The most holds where the least is longer.
        (kept().most(seconds(60)), 0, 60),
    ] {
        let clock = StoppedClock::default();
        let http = answering([lasting(said, "one"), lasting(said, "two")]);
        assert_eq!(asked(&kept, &http, &clock), Ok(endpoint("one")));
        clock.advance(seconds(lasts - 1));
        assert_eq!(asked(&kept, &http, &clock), Ok(endpoint("one")));
        assert_eq!(http.sent().len(), 1, "{said} for {lasts}");
        clock.advance(seconds(1));
        assert_eq!(asked(&kept, &http, &clock), Ok(endpoint("two")));
        http.finish().unwrap();
    }
}

#[test]
fn the_kept_one_is_used_while_none_can_be_fetched_until_its_last() {
    let (kept, clock) = (kept().last(seconds(1000)), StoppedClock::default());
    asked(&kept, &answering([naming("one")]), &clock).unwrap();
    clock.advance(seconds(600));
    let down = ScriptedHttp::default().failing(Method::Get, URL, UnansweredKind::TimedOut);
    assert_eq!(asked(&kept, &down, &clock), Ok(endpoint("one")));
    down.finish().unwrap();
    // The issuer is not asked again within the least time between two.
    clock.advance(seconds(29));
    let quiet = ScriptedHttp::default();
    assert_eq!(asked(&kept, &quiet, &clock), Ok(endpoint("one")));
    quiet.finish().unwrap();
    clock.advance(seconds(1));
    let busy = answering([Response::new(503, Headers::new(), "")]);
    assert_eq!(asked(&kept, &busy, &clock), Ok(endpoint("one")));
    busy.finish().unwrap();
    // Past its last it is used no more.
    clock.advance(seconds(370));
    let down = ScriptedHttp::default().failing(Method::Get, URL, UnansweredKind::TimedOut);
    assert_eq!(asked(&kept, &down, &clock), Err(Reason::Unanswered));
    down.finish().unwrap();
}

#[test]
fn an_issuer_down_from_the_start_has_its_failure_answered_until_it_may_be_asked() {
    let (kept, clock) = (kept(), StoppedClock::default());
    let down = ScriptedHttp::default().failing(Method::Get, URL, UnansweredKind::TimedOut);
    assert_eq!(asked(&kept, &down, &clock), Err(Reason::Unanswered));
    clock.advance(seconds(29));
    let quiet = ScriptedHttp::default();
    assert_eq!(asked(&kept, &quiet, &clock), Err(Reason::Unanswered));
    quiet.finish().unwrap();
    clock.advance(seconds(1));
    let http = answering([naming("one")]);
    assert_eq!(asked(&kept, &http, &clock), Ok(endpoint("one")));
    http.finish().unwrap();
    down.finish().unwrap();
}

#[test]
fn an_answer_is_read_for_the_issuer_it_was_asked_for() {
    let (kept, clock) = (kept(), StoppedClock::default());
    let other = r#"{"issuer":"https://other.example","token_endpoint":"https://other.example/t"}"#;
    let http = answering([Response::new(200, Headers::new(), other)]);
    assert_eq!(asked(&kept, &http, &clock), Err(Reason::Issuer));
    http.finish().unwrap();
}

#[test]
fn who_comes_while_the_issuer_is_asked_waits_and_asks_nothing() {
    let (kept, clock) = (kept(), StoppedClock::default());
    let slow = ScriptedHttp::default().silent(Method::Get, URL);
    let http = answering([naming("one")]);
    let mut first = Box::pin(kept.metadata(&slow, &clock));
    assert!(poll_once(first.as_mut()).is_pending());
    let mut second = pin!(kept.metadata(&http, &clock));
    let mut third = pin!(kept.metadata(&http, &clock));
    assert!(poll_once(second.as_mut()).is_pending());
    assert!(poll_once(third.as_mut()).is_pending());
    assert_eq!(http.sent().len(), 0, "one request at a time");
    // The first is dropped, as its request went away, and the next asks at
    // once, since nothing is kept.
    drop(first);
    let Poll::Ready(given) = poll_once(second.as_mut()) else {
        panic!("the turn was left to it");
    };
    assert_eq!(
        given.unwrap().token_endpoint(),
        Some("https://id.example/one")
    );
    let Poll::Ready(given) = poll_once(third.as_mut()) else {
        panic!("the turn was left to it");
    };
    assert_eq!(
        given.unwrap().token_endpoint(),
        Some("https://id.example/one")
    );
    assert_eq!(http.sent().len(), 1, "the third found what the second read");
    http.finish().unwrap();
    slow.finish().unwrap();
}

#[test]
fn the_kept_one_is_given_while_the_issuer_is_asked_again() {
    let (kept, clock) = (kept(), StoppedClock::default());
    asked(&kept, &answering([naming("one")]), &clock).unwrap();
    clock.advance(seconds(600));
    let slow = ScriptedHttp::default().silent(Method::Get, URL);
    let mut asking = Box::pin(kept.metadata(&slow, &clock));
    assert!(poll_once(asking.as_mut()).is_pending());
    let quiet = ScriptedHttp::default();
    assert_eq!(asked(&kept, &quiet, &clock), Ok(endpoint("one")));
    quiet.finish().unwrap();
    // It hangs up. The issuer was asked all the same, so nobody asks it
    // again within the least time.
    drop(asking);
    assert_eq!(
        asked(&kept, &ScriptedHttp::default(), &clock),
        Ok(endpoint("one"))
    );
    slow.finish().unwrap();
}

#[test]
fn its_debug_shows_what_the_issuer_publishes() {
    let shown = format!("{:?}", kept());
    assert!(
        shown.starts_with("ProviderMetadata { issuer: \"https://id.example\""),
        "{shown}"
    );
    assert!(shown.contains(URL), "{shown}");
}
