use std::future::ready;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use lunarlight_backoff::Backoff;
use lunarlight_http::{DynHttp, Headers, Method};
use lunarlight_testkit::{FakeClock, FakeRandom, ScriptedHttp};

use super::*;
use crate::Retry;
use crate::kept::{DynKept, Held};
use crate::retrying::Retrying;
use crate::testing::{ran, sendable, time};

const NOTES: &str = "https://api.example/notes?key=s3cr3t";

/// Two failures, a pause of 10 s doubling to 40 s, not jittered, and a
/// trial held for 5 s.
const TRIP: Trip = Trip {
    failures: 2,
    pause: Backoff {
        first: Duration::from_secs(10),
        longest: Duration::from_secs(40),
        jitter: false,
    },
    trial: Duration::from_secs(5),
};

fn get() -> Request {
    Request::new(Method::Get, NOTES.into())
}

fn status(status: u16) -> Response {
    Response::new(status, Headers::new(), "")
}

fn headed(status: u16, headers: &[(&str, &str)]) -> Response {
    Response::new(status, Headers::received(headers.iter().copied()), "")
}

/// A client that answers the notes with each of `statuses` in turn.
fn answering(statuses: &[u16]) -> ScriptedHttp {
    statuses
        .iter()
        .fold(ScriptedHttp::default(), |http, answer| {
            http.answering(Method::Get, NOTES, status(*answer))
        })
}

/// What `work` answers, polled once: every fake here answers at once.
fn now<F: Future>(work: F) -> F::Output {
    match lunarlight_port::poll_once(work) {
        std::task::Poll::Ready(answer) => answer,
        std::task::Poll::Pending => panic!("the work did not answer at once"),
    }
}

/// The status a send answered, or the kind and reason of its refusal.
fn sent(breaking: &impl Http) -> Result<u16, (UnansweredKind, String)> {
    now(breaking.send(get()))
        .map(|response| response.status)
        .map_err(|error| (error.unanswered(), error.reason().to_owned()))
}

#[test]
fn it_opens_after_the_trip_s_failures_and_refuses_without_asking() {
    let http = answering(&[503, 500]);
    let clock = FakeClock::default();
    let held = Held::default();
    let breaking = Breaking::new(&http, &clock, &held, TRIP);
    assert_eq!(sent(&breaking), Ok(503));
    assert_eq!(sent(&breaking), Ok(500));
    let (kind, reason) = sent(&breaking).unwrap_err();
    assert_eq!(kind, UnansweredKind::Refused);
    assert_eq!(reason, "the breaker is open until 1970-01-01T00:00:10Z");
    assert!(!reason.contains("s3cr3t"));
    assert_eq!(http.sent().len(), 2);
    assert_eq!(held.breaker().trips(), 1);
    http.finish().unwrap();
}

#[test]
fn a_trial_closes_it_and_one_at_a_time_is_let_through() {
    let http = answering(&[503, 503, 200, 200]);
    let clock = FakeClock::default();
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
            headed(429, &[("retry-after", "120")]),
            Outcome::Throttled(Some(Duration::from_secs(120))),
        ),
        (
            headed(403, &[("retry-after", "30")]),
            Outcome::Throttled(Some(Duration::from_secs(30))),
        ),
        (
            headed(403, &[("x-ratelimit-remaining", "0")]),
            Outcome::Throttled(None),
        ),
        (status(403), Outcome::Answered),
        (headed(503, &[("retry-after", "30")]), failed),
    ] {
        assert_eq!(
            outcome(&Ok(answer.clone()), &[]),
            expected,
            "{}",
            answer.status
        );
    }
    for (unanswered, expected) in [
        (UnansweredKind::Refused, Outcome::Untold),
        (UnansweredKind::Unconnected, failed),
        (UnansweredKind::Broken, failed),
        (UnansweredKind::TimedOut, failed),
    ] {
        let error = HttpError::new(unanswered, &NOTES.into(), "nothing");
        assert_eq!(outcome(&Err(error), &[]), expected);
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
        outcome(&Ok(graphql.clone()), &hints),
        Outcome::Throttled(Some(Duration::from_secs(7)))
    );
    assert_eq!(
        outcome(&Ok(graphql.clone()), &[limited]),
        Outcome::Throttled(None)
    );
    assert_eq!(outcome(&Ok(graphql), &[]), Outcome::Answered);
    // A 403 whose wait a hint reads is a rate limit, and one without is not.
    let forbidden = Response::new(403, Headers::new(), r#"{"retry_in":3}"#);
    assert_eq!(
        outcome(&Ok(forbidden.clone()), std::slice::from_ref(&wait)),
        Outcome::Throttled(Some(Duration::from_secs(3)))
    );
    let named = Response::new(500, Headers::new(), r#"{"retry_in":3}"#);
    assert_eq!(outcome(&Ok(named), &[wait]), Outcome::Failed(None));
    let headed = headed(429, &[("retry-after", "9")]);
    let read = Hint::seconds(["none"]);
    assert_eq!(
        outcome(&Ok(headed), &[read]),
        Outcome::Throttled(Some(Duration::from_secs(9)))
    );
    let breaking = Breaking::new((), (), (), TRIP).hinted(Hint::seconds(["retry_in"]));
    assert_eq!(breaking.hints.len(), 1);
}

#[test]
fn a_rate_limit_opens_it_at_once_for_the_wait_named() {
    let http = ScriptedHttp::default().answering(
        Method::Get,
        NOTES,
        headed(429, &[("retry-after", "25")]),
    );
    let clock = FakeClock::default();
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
    let clock = FakeClock::default();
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
    let clock = FakeClock::default();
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
    let clock = FakeClock::default();
    let held = Held::default();
    let breaking = Breaking::new(&http, &clock, &held, TRIP);
    assert_eq!(sent(&breaking).unwrap_err().0, UnansweredKind::Refused);
    assert_eq!(held.breaker(), Breaker::CLOSED);
    http.finish().unwrap();
}

/// A store that fails each read, or each write, or loses each write to
/// another, as it is told.
#[derive(Debug, Default)]
struct Failing {
    unread: bool,
    unwritten: bool,
    swaps: AtomicUsize,
    kept: Mutex<Breaker>,
}

impl Kept for Failing {
    fn read(&self) -> impl Future<Output = Result<Breaker, KeptError>> + Send {
        ready(if self.unread {
            Err(KeptError::new(
                "postgres://keeper:hunter2@db.example/breakers is down",
            ))
        } else {
            Ok(*self.kept.lock().unwrap())
        })
    }

    fn swap(
        &self,
        _read: Breaker,
        _now: Breaker,
    ) -> impl Future<Output = Result<bool, KeptError>> + Send {
        self.swaps.fetch_add(1, Ordering::SeqCst);
        if self.unwritten {
            return ready(Err(KeptError::new("the store is read-only")));
        }
        // Another came first, and closed it.
        *self.kept.lock().unwrap() = Breaker::CLOSED;
        ready(Ok(false))
    }
}

#[test]
fn a_store_that_cannot_be_read_refuses_every_request() {
    let http = ScriptedHttp::default();
    let clock = FakeClock::default();
    let store = Failing {
        unread: true,
        ..Failing::default()
    };
    let breaking = Breaking::new(&http, &clock, &store, TRIP);
    let (kind, reason) = sent(&breaking).unwrap_err();
    assert_eq!(kind, UnansweredKind::Refused);
    assert!(
        reason.starts_with("the breaker's state could not be kept: "),
        "{reason}"
    );
    assert!(!reason.contains("hunter2"), "{reason}");
    let tripped = now(breaking.admit()).unwrap_err();
    assert_eq!(tripped.kind(), "unkept");
    assert!(matches!(tripped, Tripped::Unkept(_)));
    http.finish().unwrap();
}

#[test]
fn a_store_that_loses_every_change_refuses_the_trial() {
    let http = ScriptedHttp::default();
    let clock = FakeClock::at(Timestamp::UNIX_EPOCH + Duration::from_secs(60));
    let store = Failing {
        kept: Mutex::new(half_open()),
        ..Failing::default()
    };
    // The trial's hold is lost to another, who closed the breaker: read
    // again, it lets the request through as a closed one, and writes
    // nothing.
    let breaking = Breaking::new(&http, &clock, &store, TRIP);
    let admitted = now(breaking.admit()).unwrap();
    assert_eq!(admitted.kind(), AdmissionKind::Closed);
    assert_eq!(store.swaps.load(Ordering::SeqCst), 1);
    let always = Losing::default();
    let breaking = Breaking::new(&http, &clock, &always, TRIP);
    let tripped = now(breaking.admit()).unwrap_err();
    assert_eq!(
        tripped.to_string(),
        "the breaker's state could not be kept: the breaker was changed by another each of the 8 times it was read"
    );
    assert_eq!(always.swaps.load(Ordering::SeqCst), 8);
    http.finish().unwrap();
}

/// A store that keeps a half-open breaker and loses every write to another.
#[derive(Debug, Default)]
struct Losing {
    swaps: AtomicUsize,
}

impl Kept for Losing {
    fn read(&self) -> impl Future<Output = Result<Breaker, KeptError>> + Send {
        ready(Ok(half_open()))
    }

    fn swap(&self, _: Breaker, _: Breaker) -> impl Future<Output = Result<bool, KeptError>> + Send {
        self.swaps.fetch_add(1, Ordering::SeqCst);
        ready(Ok(false))
    }
}

/// A breaker that opened at 1970 for 10 s, so half-open from then on.
fn half_open() -> Breaker {
    let mut breaker = Breaker::CLOSED;
    let at = Timestamp::UNIX_EPOCH;
    for _ in 0..2 {
        let admitted = breaker.admit(&TRIP, at);
        breaker.settle(&TRIP, admitted, Outcome::Failed(None), at, None);
    }
    breaker
}

#[test]
fn a_store_that_fails_after_the_request_went_leaves_the_answer() {
    let http = answering(&[503, 200]);
    let clock = FakeClock::default();
    let store = Failing {
        unwritten: true,
        ..Failing::default()
    };
    let breaking = Breaking::new(&http, &clock, &store, TRIP);
    // The failure is not kept, and the answer is still the answer.
    assert_eq!(sent(&breaking), Ok(503));
    let settled = now(breaking.settle(now(breaking.admit()).unwrap(), Outcome::Failed(None)));
    assert_eq!(settled.unwrap_err().to_string(), "the store is read-only");
    // An answer leaves a closed breaker closed, which needs no write.
    assert_eq!(sent(&breaking), Ok(200));
    http.finish().unwrap();
}

#[test]
fn inside_retrying_a_refused_request_is_not_sent_again() {
    let http = answering(&[503, 503]);
    let (clock, timer) = time();
    let held = Held::default();
    let breaking = Breaking::new(&http, &clock, &held, TRIP);
    let retrying = Retrying::new(&breaking, &clock, &timer, Retry::STANDARD);
    let answer = ran(&timer, retrying.send(get()));
    assert_eq!(answer.unwrap_err().unanswered(), UnansweredKind::Refused);
    assert_eq!(http.sent().len(), 2);
    http.finish().unwrap();
}

#[test]
fn it_is_an_http_of_any_kind_and_shows_no_closure() {
    let http = answering(&[200]);
    let clock = FakeClock::default();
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
        shown.ends_with("hints: [], targeted: true, drawing: false }"),
        "{shown}"
    );
    http.finish().unwrap();
}

#[test]
fn a_held_breaker_is_swapped_only_where_it_is_still_what_was_read() {
    let held = Held::new(half_open());
    let read = now(held.read()).unwrap();
    assert_eq!(read, half_open());
    assert_eq!(now(held.swap(Breaker::CLOSED, Breaker::CLOSED)), Ok(false));
    assert_eq!(held.breaker(), read);
    assert_eq!(now(held.swap(read, Breaker::CLOSED)), Ok(true));
    assert_eq!(held.breaker(), Breaker::CLOSED);
}

#[test]
fn a_refusal_names_its_kind_and_nothing_of_the_request() {
    let until = Timestamp::UNIX_EPOCH;
    let unkept = Tripped::Unkept(KeptError::new(
        "token=ghp_0123456789abcdefghijklmnopqrstuvwxyzAB",
    ));
    assert_eq!(Tripped::Open { until }.kind(), "open");
    assert_eq!(unkept.kind(), "unkept");
    assert!(!unkept.to_string().contains("ghp_0123"), "{unkept}");
    assert!(!format!("{unkept:?}").contains("ghp_0123"));
    let error: &dyn std::error::Error = &unkept;
    assert!(error.source().is_none());
}
