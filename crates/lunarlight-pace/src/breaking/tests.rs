use std::time::Duration;

use lunarlight_backoff::Backoff;
use lunarlight_http::{DynHttp, Headers, Method};
use lunarlight_said::Says as _;
use lunarlight_testkit::{FakeRandom, ScriptedHttp, StoppedClock, sendable};

use super::*;
use crate::Retry;
use crate::kept::{DynKept, Held};
use crate::retrying::Retrying;
use crate::testing::{NOTES, answered, answering, status, time};

/// Two failures, a pause of 10 s doubling to 40 s, not jittered, and a
/// trial held for 5 s.
const TRIP: Trip = Trip {
    failures: 2,
    pause: Backoff::new(Duration::from_secs(10), Duration::from_secs(40)),
    trial: Duration::from_secs(5),
};

fn get() -> Request {
    Request::new(Method::Get, NOTES.into())
}

/// What `work` answers, polled once: every fake here answers at once.
fn now<F: Future>(work: F) -> F::Output {
    lunarlight_testkit::answered(work).unwrap()
}

/// The status a send answered, or the kind and reason of its refusal.
fn sent(breaking: &impl Http) -> Result<u16, (UnansweredKind, String)> {
    now(breaking.send(get()))
        .map(|response| response.status)
        .map_err(|error| (error.unanswered(), error.reason().to_owned()))
}

#[test]
fn a_request_no_client_sends_is_refused_before_the_breaker_is_read() {
    let http = answering(&[503, 500]);
    let clock = StoppedClock::default();
    let held = Held::default();
    let breaking = Breaking::new(&http, &clock, &held, TRIP);
    let unwritten = get().identified("bot\n1");
    let refused = now(breaking.send(unwritten.clone())).unwrap_err();
    assert_eq!(Some(refused), unwritten.unsendable());
    assert_eq!(http.sent().len(), 0);
    assert_eq!(held.breaker(), Breaker::default());
    // Open, the breaker is not what refuses it either.
    assert_eq!(sent(&breaking), Ok(503));
    assert_eq!(sent(&breaking), Ok(500));
    let refused = now(breaking.send(unwritten.clone())).unwrap_err();
    assert_eq!(refused.unanswered(), UnansweredKind::Unsendable);
    http.finish().unwrap();
}

#[test]
fn it_opens_after_the_trip_s_failures_and_refuses_without_asking() {
    let http = answering(&[503, 500]);
    let clock = StoppedClock::default();
    let held = Held::default();
    let breaking = Breaking::new(&http, &clock, &held, TRIP);
    assert_eq!(sent(&breaking), Ok(503));
    assert_eq!(sent(&breaking), Ok(500));
    let (kind, reason) = sent(&breaking).unwrap_err();
    assert_eq!(kind, UnansweredKind::Refused);
    assert_eq!(reason, "the breaker is open until 1970-01-01T00:00:10Z");
    assert_eq!(http.sent().len(), 2);
    assert_eq!(held.breaker().trips(), 1);
    http.finish().unwrap();
}

#[test]
fn a_trial_closes_it_and_one_at_a_time_is_let_through() {
    let http = answering(&[503, 503, 200, 200]);
    let clock = StoppedClock::default();
    let held = Held::default();
    let breaking = Breaking::new(&http, &clock, &held, TRIP);
    sent(&breaking).unwrap();
    sent(&breaking).unwrap();
    clock.advance(Duration::from_secs(10));
    let trial = now(breaking.admit()).unwrap();
    assert_eq!(trial.kind(), AdmissionKind::Trial);
    let trying = now(breaking.admit()).unwrap_err();
    assert_eq!(trying.kind(), "trying");
    assert_eq!(
        trying.to_string(),
        "the breaker is half-open, and another request is its trial until 1970-01-01T00:00:15Z"
    );
    now(breaking.settle(trial, Outcome::Answered)).unwrap();
    assert_eq!(held.breaker(), Breaker::CLOSED);
    assert_eq!(sent(&breaking), Ok(200));
    assert_eq!(sent(&breaking), Ok(200));
    http.finish().unwrap();
}

#[test]
fn a_trial_given_up_as_it_goes_says_nothing_and_the_next_is_the_trial() {
    let http = answering(&[503, 503]).silent(Method::Get, NOTES).answering(
        Method::Get,
        NOTES,
        status(200),
    );
    let clock = StoppedClock::default();
    let held = Held::default();
    let breaking = Breaking::new(&http, &clock, &held, TRIP);
    sent(&breaking).unwrap();
    sent(&breaking).unwrap();
    clock.advance(Duration::from_secs(10));
    // The trial goes, and is given up before its answer comes.
    assert!(lunarlight_port::poll_once(breaking.send(get())).is_pending());
    assert!(held_trial(&breaking).is_some());
    // The next admission settles it as saying nothing, so the next request
    // is the trial, and not refused as another's is out.
    assert_eq!(sent(&breaking), Ok(200));
    assert_eq!(held.breaker(), Breaker::CLOSED);
    assert_eq!(held_trial(&breaking), None);
    http.finish().unwrap();
}

/// The trial `breaking` has yet to settle as saying nothing.
fn held_trial<H, C, K>(breaking: &Breaking<H, C, K>) -> Option<Admission> {
    *super::held(&breaking.unsettled)
}

#[test]
fn a_request_given_up_through_a_closed_breaker_leaves_nothing_to_settle() {
    let http = ScriptedHttp::default()
        .silent(Method::Get, NOTES)
        .silent(Method::Get, NOTES);
    let clock = StoppedClock::default();
    let breaking = Breaking::new(&http, &clock, Held::default(), TRIP);
    for _ in 0..2 {
        assert!(lunarlight_port::poll_once(breaking.send(get())).is_pending());
        assert_eq!(held_trial(&breaking), None);
    }
    http.finish().unwrap();
}

#[test]
fn of_two_trials_given_up_the_later_is_settled() {
    for later_first in [true, false] {
        let http = answering(&[503, 503])
            .silent(Method::Get, NOTES)
            .silent(Method::Get, NOTES);
        let clock = StoppedClock::default();
        let breaking = Breaking::new(&http, &clock, Held::default(), TRIP);
        sent(&breaking).unwrap();
        sent(&breaking).unwrap();
        clock.advance(Duration::from_secs(10));
        let mut earlier = Box::pin(breaking.send(get()));
        assert!(lunarlight_port::poll_once(earlier.as_mut()).is_pending());
        // The hold of the first runs out, so a second goes as the trial.
        clock.advance(Duration::from_secs(5));
        let mut later = Box::pin(breaking.send(get()));
        assert!(lunarlight_port::poll_once(later.as_mut()).is_pending());
        if later_first {
            drop(later);
            drop(earlier);
        } else {
            drop(earlier);
            drop(later);
        }
        // The second held the breaker, and is given back.
        let next = now(breaking.admit()).unwrap();
        assert_eq!(next.kind(), AdmissionKind::Trial, "{later_first}");
        http.finish().unwrap();
    }
}

#[test]
fn a_breaker_open_past_the_latest_timestamp_is_open_until_its_last_millisecond() {
    let endless = Trip {
        failures: 1,
        pause: Backoff::new(Duration::MAX, Duration::MAX),
        trial: Duration::from_secs(1),
    };
    let http = answering(&[503]);
    let clock = StoppedClock::default();
    let breaking = Breaking::new(&http, &clock, Held::default(), endless);
    assert_eq!(sent(&breaking), Ok(503));
    let tripped = now(breaking.admit()).unwrap_err();
    // The last millisecond of the latest second a timestamp holds, as the
    // twin writes it, whose dates hold no finer.
    assert_eq!(
        tripped.to_string(),
        "the breaker is open until 9999-12-30T22:00:00.999Z"
    );
    http.finish().unwrap();
}

#[test]
fn which_answers_are_failures() {
    let failed = Outcome::Failed(None);
    for (answer, expected) in [
        (status(500), failed),
        (status(503), failed),
        (status(599), failed),
        (status(408), failed),
        (status(501), Outcome::Answered),
        (status(600), Outcome::Answered),
        (status(200), Outcome::Answered),
        (status(304), Outcome::Answered),
        (status(400), Outcome::Answered),
        (status(401), Outcome::Answered),
        (status(404), Outcome::Answered),
        (status(499), Outcome::Answered),
        (status(429), Outcome::Throttled(None)),
        (
            answered(429, &[("retry-after", "120")]),
            Outcome::Throttled(Some(Duration::from_secs(120))),
        ),
        (
            answered(403, &[("retry-after", "30")]),
            Outcome::Throttled(Some(Duration::from_secs(30))),
        ),
        (
            answered(403, &[("x-ratelimit-remaining", "0")]),
            Outcome::Throttled(None),
        ),
        (status(403), Outcome::Answered),
        (answered(503, &[("retry-after", "30")]), failed),
    ] {
        assert_eq!(
            outcome(&Ok(answer.clone()), &[], true),
            expected,
            "{}",
            answer.status
        );
    }
    for (unanswered, expected) in [
        (UnansweredKind::Unsendable, Outcome::Untold),
        (UnansweredKind::Refused, Outcome::Untold),
        (UnansweredKind::Unconnected, failed),
        (UnansweredKind::Broken, failed),
        (UnansweredKind::TimedOut, failed),
    ] {
        let error = HttpError::new(unanswered, &NOTES.into(), "nothing");
        assert_eq!(outcome(&Err(error), &[], true), expected);
    }
}

#[test]
fn a_hint_reads_a_rate_limit_in_a_body() {
    let limited = Hint::rate_limited(["errors", "type"], "RATE_LIMITED");
    let wait = Hint::seconds(["retry_in"]);
    let graphql = Response::new(
        200,
        Headers::new(),
        r#"{"errors":[{"type":"RATE_LIMITED"}],"retry_in":7}"#,
    );
    let hints = [limited.clone(), wait.clone()];
    assert_eq!(
        outcome(&Ok(graphql.clone()), &hints, true),
        Outcome::Throttled(Some(Duration::from_secs(7)))
    );
    assert_eq!(
        outcome(&Ok(graphql.clone()), &[limited], true),
        Outcome::Throttled(None)
    );
    assert_eq!(outcome(&Ok(graphql), &[], true), Outcome::Answered);
    // A 403 whose wait a hint reads is a rate limit, and one without is not.
    let forbidden = Response::new(403, Headers::new(), r#"{"retry_in":3}"#);
    assert_eq!(
        outcome(&Ok(forbidden.clone()), std::slice::from_ref(&wait), true),
        Outcome::Throttled(Some(Duration::from_secs(3)))
    );
    let named = Response::new(500, Headers::new(), r#"{"retry_in":3}"#);
    assert_eq!(outcome(&Ok(named), &[wait], true), Outcome::Failed(None));
    let headed = answered(429, &[("retry-after", "9")]);
    let read = Hint::seconds(["none"]);
    assert_eq!(
        outcome(&Ok(headed), &[read], true),
        Outcome::Throttled(Some(Duration::from_secs(9)))
    );
    let breaking = Breaking::new((), (), (), TRIP).hinted(Hint::seconds(["retry_in"]));
    assert_eq!(breaking.hints.len(), 1);
}

#[test]
fn a_rate_limit_s_reset_is_read_unless_it_is_turned_off() {
    let reset = answered(429, &[("ratelimit-reset", "45")]);
    assert_eq!(
        outcome(&Ok(reset.clone()), &[], true),
        Outcome::Throttled(Some(Duration::from_secs(45)))
    );
    assert_eq!(outcome(&Ok(reset), &[], false), Outcome::Throttled(None));
    let after = answered(429, &[("retry-after", "3"), ("ratelimit-reset", "45")]);
    assert_eq!(
        outcome(&Ok(after), &[], false),
        Outcome::Throttled(Some(Duration::from_secs(3)))
    );
    assert!(Breaking::new((), (), (), TRIP).reset);
    assert!(!Breaking::new((), (), (), TRIP).reset(false).reset);
}

#[test]
fn a_breaker_that_reads_no_reset_pauses_for_its_own_wait() {
    let reset = || answered(429, &[("ratelimit-reset", "35")]);
    let http = ScriptedHttp::default()
        .answering(Method::Get, NOTES, reset())
        .answering(Method::Get, NOTES, reset());
    let clock = StoppedClock::default();
    let (read, unread) = (Held::default(), Held::default());
    assert_eq!(sent(&Breaking::new(&http, &clock, &read, TRIP)), Ok(429));
    let blind = Breaking::new(&http, &clock, &unread, TRIP).reset(false);
    assert_eq!(sent(&blind), Ok(429));
    assert_eq!(
        read.breaker().open_until(),
        Some(Timestamp::UNIX_EPOCH + Duration::from_secs(35))
    );
    assert_ne!(read.breaker().open_until(), unread.breaker().open_until());
    http.finish().unwrap();
}

#[test]
fn a_rate_limit_opens_it_at_once_for_the_wait_named() {
    let http = ScriptedHttp::default().answering(
        Method::Get,
        NOTES,
        answered(429, &[("retry-after", "25")]),
    );
    let clock = StoppedClock::default();
    let held = Held::default();
    let breaking = Breaking::new(&http, &clock, &held, TRIP);
    assert_eq!(sent(&breaking), Ok(429));
    assert_eq!(
        held.breaker().open_until(),
        Some(Timestamp::UNIX_EPOCH + Duration::from_secs(25))
    );
    assert_eq!(sent(&breaking).unwrap_err().0, UnansweredKind::Refused);
    http.finish().unwrap();
}

#[test]
fn a_failure_is_counted_against_its_target() {
    let http = answering(&[503, 503, 503]);
    let clock = StoppedClock::default();
    let held = Held::default();
    let site = |request: &Request| {
        let url = request.url.expose();
        Some(Target::of(if url.ends_with("other") {
            "other"
        } else {
            "one"
        }))
    };
    let breaking = Breaking::new(&http, &clock, &held, TRIP).targeted(site);
    for _ in 0..3 {
        assert_eq!(sent(&breaking), Ok(503));
    }
    assert_eq!(held.breaker().failures(), 1);
    assert_eq!(held.breaker().target(), Some(Target::of("one")));
    let other = ScriptedHttp::default().answering(
        Method::Get,
        "https://api.example/notes?other",
        status(503),
    );
    let breaking = Breaking::new(&other, &clock, &held, TRIP).targeted(site);
    let answer = now(breaking.send(Request::new(
        Method::Get,
        "https://api.example/notes?other".into(),
    )));
    assert_eq!(answer.map(|response| response.status), Ok(503));
    assert_eq!(held.breaker().trips(), 1);
    http.finish().unwrap();
    other.finish().unwrap();
}

#[test]
fn a_jittered_pause_is_moved_by_a_draw_from_the_source() {
    let trip = Trip {
        pause: Backoff {
            jitter: true,
            ..TRIP.pause
        },
        ..TRIP
    };
    let http = answering(&[503, 503]);
    let clock = StoppedClock::default();
    let held = Held::default();
    let breaking =
        Breaking::new(&http, &clock, &held, trip).drawing(FakeRandom::of([0, 0, 0x80, 0]));
    sent(&breaking).unwrap();
    sent(&breaking).unwrap();
    // 10 s jittered with a draw of 32,768: half, and half of the half.
    assert_eq!(
        held.breaker().open_until(),
        Some(Timestamp::UNIX_EPOCH + Duration::from_millis(7_500))
    );
    let whole = Held::default();
    let again = answering(&[503, 503]);
    let undrawn = Breaking::new(&again, &clock, &whole, trip);
    sent(&undrawn).unwrap();
    sent(&undrawn).unwrap();
    assert_eq!(
        whole.breaker().open_until(),
        Some(Timestamp::UNIX_EPOCH + Duration::from_secs(10))
    );
    http.finish().unwrap();
    again.finish().unwrap();
}

#[test]
fn a_refused_request_says_nothing_of_the_service() {
    let http = ScriptedHttp::default().failing(Method::Get, NOTES, UnansweredKind::Refused);
    let clock = StoppedClock::default();
    let held = Held::default();
    let breaking = Breaking::new(&http, &clock, &held, TRIP);
    assert_eq!(sent(&breaking).unwrap_err().0, UnansweredKind::Refused);
    assert_eq!(held.breaker(), Breaker::CLOSED);
    http.finish().unwrap();
}

/// A breaker that a rate limit opened at 1970 for a minute.
fn limited() -> Breaker {
    let mut breaker = Breaker::CLOSED;
    let at = Timestamp::UNIX_EPOCH;
    let admitted = breaker.admit(&TRIP, at);
    let named = Outcome::Throttled(Some(Duration::from_mins(1)));
    breaker.settle(&TRIP, admitted, named, at, None);
    breaker
}

#[test]
fn inside_retrying_a_refused_request_is_not_sent_again() {
    let http = answering(&[503, 503]);
    let (clock, timer) = time();
    let held = Held::default();
    let breaking = Breaking::new(&http, &clock, &held, TRIP);
    let retrying = Retrying::new(&breaking, &clock, &timer, Retry::STANDARD);
    let answer = timer.ran(retrying.send(get())).unwrap();
    assert_eq!(answer.unwrap_err().unanswered(), UnansweredKind::Refused);
    assert_eq!(http.sent().len(), 2);
    http.finish().unwrap();
}

#[test]
fn it_is_an_http_of_any_kind_and_shows_no_closure() {
    let http = answering(&[200]);
    let clock = StoppedClock::default();
    let boxed: Box<dyn DynKept> = Box::new(Held::default());
    let breaking = Breaking::new(&http, &clock, boxed, TRIP)
        .targeted(|_| None)
        .drawing(FakeRandom::of([]));
    let dynamic: &dyn DynHttp = &breaking;
    let _held =
        sendable(Breaking::new(&http, &clock, Held::default(), TRIP).drawing(FakeRandom::of([])));
    let answer = now(dynamic.send(get()));
    assert_eq!(answer.map(|response| response.status), Ok(200));
    let shown = format!(
        "{:?}",
        Breaking::new((), (), Held::default(), TRIP).targeted(|_| None)
    );
    assert!(
        shown.starts_with("Breaking { client: (), clock: (), kept: Held("),
        "{shown}"
    );
    assert!(
        shown.ends_with(
            "hints: [], reset: true, targeted: true, drawing: false, unsettled: false }"
        ),
        "{shown}"
    );
    http.finish().unwrap();
}

#[test]
fn a_held_breaker_is_swapped_only_where_it_is_still_what_was_read() {
    let held = Held::new(limited());
    let read = now(held.read()).unwrap();
    assert_eq!(read, limited());
    assert_eq!(now(held.swap(Breaker::CLOSED, Breaker::CLOSED)), Ok(false));
    assert_eq!(held.breaker(), read);
    assert_eq!(now(held.swap(read, Breaker::CLOSED)), Ok(true));
    assert_eq!(held.breaker(), Breaker::CLOSED);
}

#[test]
fn a_refusal_names_its_kind_and_nothing_of_the_request() {
    let until = Timestamp::UNIX_EPOCH;
    let unkept = BreakingError::Unkept(KeptError::new(
        "token=ghp_0123456789abcdefghijklmnopqrstuvwxyzAB",
    ));
    assert_eq!(BreakingError::Open { until }.kind(), "open");
    assert_eq!(unkept.kind(), "unkept");
    assert_eq!(KeptError::new("").kind(), "unkept");
    // What a store said may name where it is.
    assert_eq!(
        unkept.said().json(),
        r#"{"id":"pace.breaker.unkept","arguments":{"reason":{"id":"pace.breaker.store","arguments":{"reason":null}}}}"#
    );
    assert_eq!(
        BreakingError::Open { until }.said().json(),
        r#"{"id":"pace.breaker.open","arguments":{"until":"1970-01-01T00:00:00Z"}}"#
    );
    assert!(!unkept.to_string().contains("ghp_0123"), "{unkept}");
    assert!(!format!("{unkept:?}").contains("ghp_0123"));
    let error: &dyn std::error::Error = &unkept;
    assert!(error.source().is_none());
}
