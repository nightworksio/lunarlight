//! The rate limits, which hold a request in a store.

use std::sync::Mutex;
use std::task::Poll;
use std::time::Duration;

use lunarlight_log::Line;
use lunarlight_port::poll_once;
use lunarlight_store::{Kv, Limit, Limiter, Pair, Rate, Stamped, StoreError, Versionstamp, Window};
use lunarlight_testkit::{FakeKv, LaggingKv, StoppedClock};
use serde_json::Value;

use super::*;
use crate::{Fails, RateLimits};

/// A store of buckets the test reaches, and the clock they are judged by.
#[derive(Default)]
struct Kept {
    kv: Arc<FakeKv>,
    clock: StoppedClock,
}

impl Kept {
    /// Limits kept in its store, under `limits`.
    fn limits(&self) -> RateLimits {
        RateLimits::new(Limiter::new(
            Arc::clone(&self.kv),
            self.clock.clone(),
            vec!["limits".to_owned()],
        ))
    }

    /// Fails the store's next call.
    fn fail(&self) {
        self.kv
            .fail_next(StoreError::unavailable("the store is down"));
    }
}

/// A store whose every write loses to another writer's, as a bucket
/// raced by requests sent at once does.
#[derive(Default)]
struct Raced(FakeKv);

impl Kv for Raced {
    async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
        self.0.get(key).await
    }

    fn set_if(
        &self,
        _: &[String],
        _: Vec<u8>,
        _: Option<Versionstamp>,
    ) -> impl Future<Output = Result<Option<Versionstamp>, StoreError>> + Send {
        std::future::ready(Ok(None))
    }

    async fn delete_if(&self, key: &[String], expected: Versionstamp) -> Result<bool, StoreError> {
        self.0.delete_if(key, expected).await
    }

    async fn list(&self, prefix: &[String]) -> Result<Vec<Pair>, StoreError> {
        self.0.list(prefix).await
    }
}

/// A store that answers no write.
#[derive(Default)]
struct Unheard(FakeKv);

impl Kv for Unheard {
    async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
        self.0.get(key).await
    }

    fn set_if(
        &self,
        _: &[String],
        _: Vec<u8>,
        _: Option<Versionstamp>,
    ) -> impl Future<Output = Result<Option<Versionstamp>, StoreError>> + Send {
        std::future::ready(Err(StoreError::unavailable("no answer")))
    }

    async fn delete_if(&self, key: &[String], expected: Versionstamp) -> Result<bool, StoreError> {
        self.0.delete_if(key, expected).await
    }

    async fn list(&self, prefix: &[String]) -> Result<Vec<Pair>, StoreError> {
        self.0.list(prefix).await
    }
}

/// Whoever sends a request, as one subject.
fn everyone() -> impl Fn(&http::request::Parts) -> Option<String> + Send + Sync + 'static {
    |_| Some(String::new())
}

/// A limit of `burst` requests, and one more each second.
fn per_second(name: &str, burst: u32) -> Limit {
    Limit::new(name, Rate::every(Duration::from_secs(1)).burst(burst))
}

#[test]
fn a_client_past_its_limit_is_refused_429_with_a_retry_after_and_reaches_no_handler() {
    let ran = Arc::new(AtomicUsize::new(0));
    let kept = Kept::default();
    let limits = kept
        .limits()
        .limit(per_second("per-client", 2), Fails::Closed, Peer::subject_of);
    let app = notes(&ran).cors(cors()).rate_limits(limits);
    let origin = ("origin", "https://app.example");
    let get = || from(request(Method::GET, &[origin]), [192, 0, 2, 7]);
    assert_eq!(answered(&app, get()).status(), StatusCode::OK);
    assert_eq!(answered(&app, get()).status(), StatusCode::OK);
    let refused = answered(&app, get());
    assert_eq!(refused.status(), StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(kind(&refused), "rate_limited");
    assert_eq!(refused.headers()[RETRY_AFTER], "1");
    assert_eq!(
        refused.headers()["access-control-allow-origin"],
        "https://app.example"
    );
    assert_eq!(ran.load(Ordering::SeqCst), 2);
    // Another client has a bucket of its own.
    let other = from(request(Method::GET, &[]), [192, 0, 2, 8]);
    assert_eq!(answered(&app, other).status(), StatusCode::OK);
    // A request whose host names no client is not held by a limit of clients.
    assert_eq!(
        answered(&app, request(Method::GET, &[])).status(),
        StatusCode::OK
    );
    kept.clock.advance(Duration::from_millis(1500));
    assert_eq!(answered(&app, get()).status(), StatusCode::OK);
}

/// What `answer` says the limits allow, and what is left of them.
fn said(answer: &crate::Response) -> [Option<&str>; 2] {
    ["ratelimit-policy", "ratelimit"].map(|name| {
        let field = answer.headers().get(name);
        field.map(|value| value.to_str().unwrap())
    })
}

#[test]
fn a_limited_answer_says_what_is_left_and_when_it_is_whole_or_when_to_ask_again() {
    let ran = Arc::new(AtomicUsize::new(0));
    let kept = Kept::default();
    let minute = Window::of(Duration::from_mins(1)).holds(50);
    let limits = kept
        .limits()
        .limit(per_second("per-client", 2), Fails::Closed, everyone())
        .limit(Limit::new("everyone", minute), Fails::Closed, everyone())
        .limit(
            Limit::new("unpaced", Rate::UNPACED),
            Fails::Closed,
            everyone(),
        );
    let app = notes(&ran).rate_limits(limits);
    let ask = || answered(&app, request(Method::GET, &[]));
    let policy = Some(r#""per-client";q=2;w=2, "everyone";q=50;w=60"#);
    assert_eq!(said(&ask()), [policy, Some(r#""per-client";a=1;w=1"#)]);
    kept.clock.advance(Duration::from_millis(500));
    assert_eq!(said(&ask()), [policy, Some(r#""per-client";a=0;w=2"#)]);
    let refused = ask();
    assert_eq!(refused.headers()[RETRY_AFTER], "1");
    assert_eq!(said(&refused), [policy, Some(r#""per-client";a=0;w=1"#)]);
}

#[test]
fn an_answer_says_nothing_of_a_limit_that_counted_nothing_or_is_not_to_be_told() {
    let ran = Arc::new(AtomicUsize::new(0));
    let limited = |limits: RateLimits| {
        let limits = limits.limit(per_second("each", 1), Fails::Open, Peer::subject_of);
        notes(&ran).rate_limits(limits)
    };
    let kept = Kept::default();
    let app = limited(kept.limits());
    let nobody = answered(&app, request(Method::GET, &[]));
    assert_eq!(said(&nobody), [None, None]);
    let app = limited(kept.limits().untold());
    let client = || from(request(Method::GET, &[]), [192, 0, 2, 7]);
    assert_eq!(said(&answered(&app, client())), [None, None]);
    let refused = answered(&app, client());
    assert_eq!(refused.status(), StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(said(&refused), [None, None]);
    assert!(refused.headers().contains_key(RETRY_AFTER));
    let uncounted = limited(kept.limits());
    kept.fail();
    let answer = answered(&uncounted, client());
    assert_eq!(answer.status(), StatusCode::OK);
    assert_eq!(said(&answer), [None, None]);
}

#[test]
fn an_answer_that_sends_a_client_elsewhere_says_nothing_of_its_limits() {
    let kept = Kept::default();
    let limits = kept
        .limits()
        .limit(per_second("each", 9), Fails::Closed, everyone());
    let app = App::new(())
        .rate_limits(limits)
        .get("/notes", || async { StatusCode::SEE_OTHER })
        .unwrap()
        .put("/notes", || async {
            let mut answer = crate::Response::new(Vec::new());
            let own = http::HeaderValue::from_static("own");
            answer.headers_mut().insert("ratelimit", own);
            answer
        })
        .unwrap();
    let sent = answered(&app, request(Method::GET, &[]));
    assert_eq!(said(&sent), [None, None]);
    let own = answered(&app, request(Method::PUT, &[]));
    assert_eq!(said(&own), [Some(r#""each";q=9;w=9"#), Some("own")]);
}

#[test]
fn a_limit_holds_only_the_requests_it_makes_a_subject_of() {
    let ran = Arc::new(AtomicUsize::new(0));
    let kept = Kept::default();
    let putting =
        |request: &http::request::Parts| (request.method == Method::PUT).then(String::new);
    let limits = kept
        .limits()
        .limit(per_second("puts", 1), Fails::Closed, putting);
    let app = notes(&ran).rate_limits(limits);
    for _ in 0..3 {
        assert_eq!(
            answered(&app, request(Method::GET, &[])).status(),
            StatusCode::OK
        );
    }
    assert_eq!(
        answered(&app, request(Method::PUT, &[])).status(),
        StatusCode::OK
    );
    let refused = answered(&app, request(Method::PUT, &[]));
    assert_eq!(refused.status(), StatusCode::TOO_MANY_REQUESTS);
    let document: Value = serde_json::from_slice(refused.body()).unwrap();
    assert_eq!(
        document["detail"],
        "the request is past the rate limit `puts`"
    );
}

/// An application of notes whose lines are kept in `lines`.
fn logged(ran: &Arc<AtomicUsize>, lines: &Arc<Mutex<Vec<String>>>) -> App<()> {
    let lines = Arc::clone(lines);
    notes(ran).log(move |line: &Line| {
        lines.lock().unwrap().push(line.to_string());
    })
}

#[test]
fn a_limit_that_fails_open_lets_a_request_through_where_its_store_fails_and_says_so() {
    let ran = Arc::new(AtomicUsize::new(0));
    let lines = Arc::new(Mutex::new(Vec::new()));
    let kept = Kept::default();
    let limits = kept.limits().limit(
        per_second("courtesy", 1),
        Fails::Open,
        |_: &http::request::Parts| Some(String::new()),
    );
    let app = logged(&ran, &lines).rate_limits(limits);
    kept.fail();
    assert_eq!(
        answered(&app, request(Method::GET, &[])).status(),
        StatusCode::OK
    );
    assert_eq!(ran.load(Ordering::SeqCst), 1);
    let lines = lines.lock().unwrap();
    assert!(
        lines
            .iter()
            .any(|line| line.starts_with("warning 1 the store of the rate limits failed")),
        "{lines:?}"
    );
}

#[test]
fn a_limit_that_fails_closed_refuses_a_request_where_its_store_fails() {
    let ran = Arc::new(AtomicUsize::new(0));
    let kept = Kept::default();
    let limits = kept.limits().limit(
        per_second("sign-in", 5),
        Fails::Closed,
        |_: &http::request::Parts| Some(String::new()),
    );
    let app = notes(&ran).rate_limits(limits);
    kept.fail();
    let refused = answered(&app, request(Method::GET, &[]));
    assert_eq!(refused.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(kind(&refused), "limit_unkept");
    assert!(!refused.headers().contains_key(RETRY_AFTER));
    assert_eq!(ran.load(Ordering::SeqCst), 0);
    assert_eq!(
        answered(&app, request(Method::GET, &[])).status(),
        StatusCode::OK
    );
}

#[test]
fn a_count_the_store_does_not_answer_is_as_its_limit_fails() {
    for (fails, status) in [
        (Fails::Open, StatusCode::OK),
        (Fails::Closed, StatusCode::SERVICE_UNAVAILABLE),
    ] {
        let ran = Arc::new(AtomicUsize::new(0));
        let limiter = Limiter::new(
            Unheard::default(),
            StoppedClock::default(),
            vec!["limits".to_owned()],
        );
        let limits = RateLimits::new(limiter).limit(per_second("one", 5), fails, everyone());
        let answer = answered(&notes(&ran).rate_limits(limits), request(Method::GET, &[]));
        assert_eq!(answer.status(), status, "{fails:?}");
    }
}

#[test]
fn where_an_open_limit_fails_beside_a_closed_one_the_closed_one_alone_holds_the_request() {
    let ran = Arc::new(AtomicUsize::new(0));
    let kept = Kept::default();
    let limits = kept
        .limits()
        .limit(per_second("courtesy", 100), Fails::Open, everyone())
        .limit(per_second("sign-in", 1), Fails::Closed, everyone());
    let app = notes(&ran).rate_limits(limits);
    // The store fails as the first limit is read: the second is asked
    // alone, and counts the request once.
    kept.fail();
    assert_eq!(
        answered(&app, request(Method::GET, &[])).status(),
        StatusCode::OK
    );
    let refused = answered(&app, request(Method::GET, &[]));
    assert_eq!(refused.status(), StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(kind(&refused), "rate_limited");
    assert_eq!(ran.load(Ordering::SeqCst), 1);
}

#[test]
fn a_bucket_raced_by_requests_sent_at_once_is_as_its_limit_fails_and_the_log_says_so() {
    let ran = Arc::new(AtomicUsize::new(0));
    let lines = Arc::new(Mutex::new(Vec::new()));
    let raced = |fails| {
        let limiter = Limiter::new(
            Raced::default(),
            StoppedClock::default(),
            vec!["limits".to_owned()],
        );
        let limits = RateLimits::new(limiter).limit(per_second("everyone", 100), fails, everyone());
        logged(&ran, &lines).rate_limits(limits)
    };
    // A shared bucket other clients raced says nothing of this one.
    let open = answered(&raced(Fails::Open), request(Method::GET, &[]));
    assert_eq!(open.status(), StatusCode::OK);
    assert_eq!(ran.load(Ordering::SeqCst), 1);
    let closed = answered(&raced(Fails::Closed), request(Method::GET, &[]));
    assert_eq!(closed.status(), StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(kind(&closed), "rate_limited");
    assert_eq!(closed.headers()[RETRY_AFTER], "1");
    assert_eq!(ran.load(Ordering::SeqCst), 1);
    let lines = lines.lock().unwrap();
    let told = lines
        .iter()
        .filter(|line| {
            line.contains("every try at a bucket of the rate limits lost to other writers")
        })
        .count();
    assert_eq!(told, 2, "{lines:?}");
}

#[test]
fn over_a_store_that_lags_a_limit_holds_a_request_where_it_fails_closed_alone() {
    for (fails, status) in [
        (Fails::Open, StatusCode::OK),
        (Fails::Closed, StatusCode::TOO_MANY_REQUESTS),
    ] {
        let ran = Arc::new(AtomicUsize::new(0));
        let limiter = Limiter::new(
            LaggingKv::new(100),
            StoppedClock::default(),
            vec!["limits".to_owned()],
        );
        let limits = RateLimits::new(limiter).limit(per_second("one", 1), fails, everyone());
        let app = notes(&ran).rate_limits(limits);
        let first = answered(&app, request(Method::GET, &[]));
        assert_eq!(first.status(), StatusCode::OK);
        let second = answered(&app, request(Method::GET, &[]));
        assert_eq!(second.status(), status, "{fails:?}");
    }
}

#[test]
fn a_closed_limit_asked_again_alone_and_raced_again_refuses_the_request_for_a_second() {
    let ran = Arc::new(AtomicUsize::new(0));
    let limiter = Limiter::new(
        Raced::default(),
        StoppedClock::default(),
        vec!["limits".to_owned()],
    );
    let limits = RateLimits::new(limiter)
        .limit(per_second("courtesy", 100), Fails::Open, everyone())
        .limit(per_second("sign-in", 100), Fails::Closed, everyone());
    let app = notes(&ran).rate_limits(limits);
    let refused = answered(&app, request(Method::GET, &[]));
    assert_eq!(refused.status(), StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(kind(&refused), "rate_limited");
    assert_eq!(refused.headers()[RETRY_AFTER], "1");
    assert_eq!(ran.load(Ordering::SeqCst), 0);
}

#[test]
fn rate_limits_show_their_limits_by_name_and_nothing_of_their_store() {
    let limits = Kept::default()
        .limits()
        .limit(per_second("per-client", 2), Fails::Closed, everyone())
        .limit(per_second("sign-in", 5), Fails::Open, everyone());
    assert_eq!(
        format!("{limits:?}"),
        r#"RateLimits { limits: ["per-client", "sign-in"], .. }"#
    );
}

#[test]
fn a_bucket_that_cannot_be_read_refuses_the_request_though_its_limit_fails_open() {
    let ran = Arc::new(AtomicUsize::new(0));
    let kept = Kept::default();
    let key = ["limits", "courtesy", ""].map(str::to_owned);
    let Poll::Ready(written) = poll_once(kept.kv.set_if(&key, b"no bucket".to_vec(), None)) else {
        panic!("a store in memory answers at once");
    };
    assert!(written.unwrap().is_some());
    let limits = kept
        .limits()
        .limit(per_second("courtesy", 100), Fails::Open, everyone());
    let app = notes(&ran).rate_limits(limits);
    let refused = answered(&app, request(Method::GET, &[]));
    assert_eq!(refused.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(kind(&refused), "limit_unkept");
    assert_eq!(ran.load(Ordering::SeqCst), 0);
}

#[cfg(feature = "problem")]
#[test]
fn a_limit_not_kept_answers_without_what_its_store_said_and_logs_it() {
    lunarlight_problem::codes! {
        index: "https://notes.example/errors",
        UNKEPT = "NOTES-503" { status: 503, title: "Unkept", docs: "A limit was not kept." },
    }
    let ran = Arc::new(AtomicUsize::new(0));
    let lines = Arc::new(Mutex::new(Vec::new()));
    let kept = Kept::default();
    let limits = kept
        .limits()
        .limit(per_second("sign-in", 5), Fails::Closed, everyone());
    let blank = logged(&ran, &lines).rate_limits(limits);
    let limits = kept
        .limits()
        .limit(per_second("sign-in", 5), Fails::Closed, everyone());
    let coded = notes(&ran)
        .codes(|refusal: &crate::Refusal| (refusal.kind() == "limit_unkept").then_some(UNKEPT))
        .rate_limits(limits);
    for app in [&blank, &coded] {
        kept.fail();
        let refused = answered(app, request(Method::GET, &[]));
        assert_eq!(refused.status(), StatusCode::SERVICE_UNAVAILABLE);
        let document = String::from_utf8(refused.body().clone()).unwrap();
        assert!(!document.contains("the store is down"), "{document}");
    }
    let lines = lines.lock().unwrap();
    assert!(
        lines.iter().any(|line| line.contains("the store is down")),
        "{lines:?}"
    );
}

#[test]
fn a_limit_that_holds_nobody_as_no_client_is_beside_the_request_says_so_once() {
    let ran = Arc::new(AtomicUsize::new(0));
    let lines = Arc::new(Mutex::new(Vec::new()));
    let kept = Kept::default();
    let limits = kept
        .limits()
        .limit(per_second("per-client", 1), Fails::Closed, Peer::subject_of)
        .limit(
            per_second("per-network", 1),
            Fails::Closed,
            Peer::subject_of,
        );
    let app = logged(&ran, &lines).rate_limits(limits);
    assert_eq!(
        answered(&app, request(Method::GET, &[])).status(),
        StatusCode::OK
    );
    let warned = || {
        let lines = lines.lock().unwrap();
        let warned = lines
            .iter()
            .filter(|line| line.contains("the request has no client beside it"))
            .count();
        (warned, lines.clone())
    };
    let (count, said) = warned();
    assert_eq!(count, 1, "{said:?}");
    let client = from(request(Method::GET, &[]), [192, 0, 2, 7]);
    assert_eq!(answered(&app, client).status(), StatusCode::OK);
    assert_eq!(warned().0, 1);
    // A limit that holds every request to a subject holds somebody,
    // whether or not a client is beside it.
    let limits = kept
        .limits()
        .limit(per_second("everyone", 5), Fails::Closed, everyone());
    let app = logged(&ran, &lines).rate_limits(limits);
    assert_eq!(
        answered(&app, request(Method::GET, &[])).status(),
        StatusCode::OK
    );
    assert_eq!(warned().0, 1);
}

#[test]
fn a_preflight_and_a_request_sent_elsewhere_cost_a_limit_nothing() {
    let ran = Arc::new(AtomicUsize::new(0));
    let kept = Kept::default();
    let limits = kept.limits().limit(
        per_second("all", 1),
        Fails::Closed,
        |_: &http::request::Parts| Some(String::new()),
    );
    let app = notes(&ran)
        .listening(listening())
        .cors(cors())
        .rate_limits(limits);
    let host = ("host", "notes.example");
    let preflight = request(
        Method::OPTIONS,
        &[
            host,
            ("origin", "https://app.example"),
            ("access-control-request-method", "PUT"),
        ],
    );
    assert_eq!(answered(&app, preflight).status(), StatusCode::NO_CONTENT);
    let elsewhere = request(Method::GET, &[("host", "attacker.example")]);
    assert_eq!(
        answered(&app, elsewhere).status(),
        StatusCode::MISDIRECTED_REQUEST
    );
    assert_eq!(
        answered(&app, request(Method::GET, &[host])).status(),
        StatusCode::OK
    );
    let refused = answered(&app, request(Method::GET, &[host]));
    assert_eq!(refused.status(), StatusCode::TOO_MANY_REQUESTS);
}
