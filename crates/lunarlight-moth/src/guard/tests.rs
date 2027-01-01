use std::net::{IpAddr, Ipv4Addr};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use http::header::{AUTHORIZATION, CONTENT_TYPE, RETRY_AFTER};
use http::{Method, Request, StatusCode};
use lunarlight_http::{Referrer, SecurityHeaders};

use crate::testing::{answered, kind, listening};
use crate::{App, Cors, Peer};

/// A request of `method` for `/notes`, with `headers`.
fn request(method: Method, headers: &[(&str, &str)]) -> Request<Vec<u8>> {
    let mut request = Request::builder().method(method).uri("/notes");
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    request.body(Vec::new()).unwrap()
}

/// The same request, from the client at `address`, as its host puts it.
fn from(mut request: Request<Vec<u8>>, address: [u8; 4]) -> Request<Vec<u8>> {
    request
        .extensions_mut()
        .insert(Peer::new(IpAddr::V4(Ipv4Addr::from(address))));
    request
}

/// An application of notes, which counts how often its handlers ran, and
/// answers `GET`, `PUT` and `OPTIONS` of `/notes`.
fn notes(ran: &Arc<AtomicUsize>) -> App<()> {
    let counted = |ran: &Arc<AtomicUsize>| {
        let ran = Arc::clone(ran);
        move || {
            ran.fetch_add(1, Ordering::SeqCst);
            async { "notes" }
        }
    };
    App::new(())
        .get("/notes", counted(ran))
        .unwrap()
        .put("/notes", counted(ran))
        .unwrap()
        .route(Method::OPTIONS, "/notes", counted(ran))
        .unwrap()
}

/// The policy that lets `https://app.example` put notes with a JSON body.
fn cors() -> Cors {
    Cors::origins(["https://app.example"])
        .unwrap()
        .methods([Method::PUT])
        .headers([CONTENT_TYPE])
        .exposed([RETRY_AFTER])
}

#[test]
fn a_request_sent_to_another_name_is_misdirected_before_its_body_or_its_route() {
    let ran = Arc::new(AtomicUsize::new(0));
    let app = notes(&ran).listening(listening());
    let mut rebound = request(Method::GET, &[("host", "attacker.example")]);
    *rebound.body_mut() = vec![0; 2_000_000];
    let answer = answered(&app, rebound);
    assert_eq!(answer.status(), StatusCode::MISDIRECTED_REQUEST);
    assert_eq!(kind(&answer), "misdirected");
    let answer = answered(&app, request(Method::GET, &[]));
    assert_eq!(answer.status(), StatusCode::MISDIRECTED_REQUEST);
    let answer = answered(
        &app,
        request(Method::GET, &[("host", "notes.example:8443")]),
    );
    assert_eq!(answer.status(), StatusCode::MISDIRECTED_REQUEST);
    assert_eq!(ran.load(Ordering::SeqCst), 0);
    let answer = answered(&app, request(Method::GET, &[("host", "Notes.Example")]));
    assert_eq!(answer.status(), StatusCode::OK);
    assert_eq!(ran.load(Ordering::SeqCst), 1);
}

/// The `Origin` a browser writes on the `POST` of a form to `to`, from a
/// page of `from` answered with the `Referrer-Policy` `policy`, both over
/// TLS: Fetch's "append a request `Origin` header", for a request that is
/// neither a `GET`, a `HEAD` nor one of CORS.
fn origin_of_a_form<'o>(policy: &str, from: &'o str, to: &str) -> &'o str {
    match policy {
        "no-referrer" => "null",
        "same-origin" if from != to => "null",
        _ => from,
    }
}

/// How `app`, which listens at `https://notes.example`, answers the form of
/// its own page `/notes`, posted as a browser posts it under the policy the
/// page was answered with.
fn own_form(app: &App<()>) -> StatusCode {
    let (host, own) = (("host", "notes.example"), "https://notes.example");
    let page = answered(app, request(Method::GET, &[host]));
    let policy = page.headers()["referrer-policy"].to_str().unwrap();
    let origin = origin_of_a_form(policy, own, own);
    let form = request(Method::POST, &[host, ("origin", origin)]);
    answered(app, form).status()
}

#[test]
fn the_form_of_an_application_s_own_page_is_let_past_under_the_policy_it_answers_with() {
    let app = || {
        App::new(())
            .listening(listening())
            .get("/notes", || async { "a form" })
            .unwrap()
            .post("/notes", || async { "kept" })
            .unwrap()
    };
    assert_eq!(own_form(&app()), StatusCode::OK);
    // An application that chooses to say nothing to itself refuses its own.
    let silent = SecurityHeaders::strict().referrer(Referrer::NoReferrer);
    let refused = own_form(&app().security_headers(silent));
    assert_eq!(refused, StatusCode::FORBIDDEN);
}

#[test]
fn a_request_from_a_page_of_another_origin_is_refused_unless_its_cors_lets_it_in() {
    let ran = Arc::new(AtomicUsize::new(0));
    let host = ("host", "notes.example");
    let guarded = notes(&ran).listening(listening());
    let evil = request(Method::PUT, &[host, ("origin", "https://evil.example")]);
    let answer = answered(&guarded, evil);
    assert_eq!(answer.status(), StatusCode::FORBIDDEN);
    assert_eq!(kind(&answer), "cross_origin");
    let app = request(Method::PUT, &[host, ("origin", "https://app.example")]);
    assert_eq!(answered(&guarded, app).status(), StatusCode::FORBIDDEN);
    assert_eq!(ran.load(Ordering::SeqCst), 0);
    let own = request(Method::PUT, &[host, ("origin", "https://notes.example")]);
    assert_eq!(answered(&guarded, own).status(), StatusCode::OK);
    let script = request(Method::PUT, &[host]);
    assert_eq!(answered(&guarded, script).status(), StatusCode::OK);

    let crossed = notes(&ran).listening(listening()).cors(cors());
    let app = request(Method::PUT, &[host, ("origin", "https://app.example")]);
    let answer = answered(&crossed, app);
    assert_eq!(answer.status(), StatusCode::OK);
    assert_eq!(
        answer.headers()["access-control-allow-origin"],
        "https://app.example"
    );
    let evil = request(Method::PUT, &[host, ("origin", "https://evil.example")]);
    assert_eq!(answered(&crossed, evil).status(), StatusCode::FORBIDDEN);
    let null = request(Method::PUT, &[host, ("origin", "null")]);
    assert_eq!(answered(&crossed, null).status(), StatusCode::FORBIDDEN);
    assert_eq!(ran.load(Ordering::SeqCst), 3);
}

#[test]
fn a_cors_of_every_origin_lets_a_page_of_another_site_past_but_with_its_browser_s_credentials() {
    let ran = Arc::new(AtomicUsize::new(0));
    let host = ("host", "notes.example");
    let app = notes(&ran).listening(listening()).cors(Cors::any());
    for origin in ["https://anyone.example", "null"] {
        let token = request(
            Method::PUT,
            &[host, ("origin", origin), ("authorization", "Bearer abc")],
        );
        let answer = answered(&app, token);
        assert_eq!(answer.status(), StatusCode::OK, "{origin}");
        assert_eq!(answer.headers()["access-control-allow-origin"], "*");
    }
    let preflight = request(
        Method::OPTIONS,
        &[
            host,
            ("origin", "https://anyone.example"),
            ("access-control-request-method", "GET"),
        ],
    );
    assert_eq!(answered(&app, preflight).status(), StatusCode::NO_CONTENT);
    assert_eq!(ran.load(Ordering::SeqCst), 2);
    for (name, value) in [("cookie", "session=abc"), ("authorization", "Basic YTpi")] {
        let ridden = request(
            Method::PUT,
            &[host, ("origin", "https://anyone.example"), (name, value)],
        );
        let answer = answered(&app, ridden);
        assert_eq!(answer.status(), StatusCode::FORBIDDEN, "{name}");
        assert_eq!(kind(&answer), "cross_origin");
    }
    assert_eq!(ran.load(Ordering::SeqCst), 2);
    let own = request(
        Method::PUT,
        &[
            host,
            ("origin", "https://notes.example"),
            ("cookie", "session=abc"),
        ],
    );
    assert_eq!(answered(&app, own).status(), StatusCode::OK);
}

#[test]
fn a_host_that_names_another_than_the_target_s_authority_is_misdirected() {
    let ran = Arc::new(AtomicUsize::new(0));
    let app = notes(&ran).listening(listening());
    let sent = |target: &str, host: &str| {
        let request = Request::get(target)
            .header("host", host)
            .body(Vec::new())
            .unwrap();
        answered(&app, request).status()
    };
    assert_eq!(
        sent("https://attacker.example/notes", "notes.example"),
        StatusCode::MISDIRECTED_REQUEST
    );
    assert_eq!(
        sent("https://notes.example:8443/notes", "notes.example"),
        StatusCode::MISDIRECTED_REQUEST
    );
    assert_eq!(ran.load(Ordering::SeqCst), 0);
    assert_eq!(
        sent("https://notes.example/notes", "notes.example:443"),
        StatusCode::OK
    );
    assert_eq!(
        sent("https://NOTES.example:443/notes", "notes.example"),
        StatusCode::OK
    );
    assert_eq!(sent("/notes", "notes.example"), StatusCode::OK);
    assert_eq!(ran.load(Ordering::SeqCst), 3);
}

#[test]
fn a_port_left_out_is_the_scheme_s_own_where_the_scheme_has_one() {
    let agree = |target: &str, host: &str| {
        let mut headers = http::HeaderMap::new();
        headers.insert("host", host.parse().unwrap());
        super::agrees(&headers, &target.parse().unwrap())
    };
    assert!(agree("http://notes.example/notes", "notes.example:80"));
    assert!(agree("http://notes.example:80/notes", "notes.example"));
    assert!(!agree("http://notes.example/notes", "notes.example:443"));
    assert!(agree("https://notes.example/notes", "notes.example:443"));
    assert!(!agree("https://notes.example/notes", "notes.example:80"));
    // A scheme of no default port names none for either.
    assert!(!agree("ws://notes.example/notes", "notes.example:80"));
    assert!(agree("ws://notes.example/notes", "notes.example"));
}

#[test]
fn a_preflight_is_answered_before_any_route_and_refused_where_it_asks_too_much() {
    let ran = Arc::new(AtomicUsize::new(0));
    let app = notes(&ran).listening(listening()).cors(cors());
    let host = ("host", "notes.example");
    let origin = ("origin", "https://app.example");
    let preflight = request(
        Method::OPTIONS,
        &[
            host,
            origin,
            ("access-control-request-method", "PUT"),
            ("access-control-request-headers", "content-type"),
        ],
    );
    let answer = answered(&app, preflight);
    assert_eq!(answer.status(), StatusCode::NO_CONTENT);
    let headers = answer.headers();
    assert_eq!(
        headers["access-control-allow-origin"],
        "https://app.example"
    );
    assert_eq!(headers["access-control-allow-methods"], "PUT");
    assert_eq!(headers["access-control-allow-headers"], "content-type");
    assert_eq!(
        headers["vary"],
        "origin, access-control-request-method, access-control-request-headers"
    );
    assert!(headers.contains_key("x-request-id"));
    assert_eq!(answer.body(), &Vec::<u8>::new());

    let asks_more = request(
        Method::OPTIONS,
        &[
            host,
            origin,
            ("access-control-request-method", "PUT"),
            (
                "access-control-request-headers",
                "content-type, authorization",
            ),
        ],
    );
    let answer = answered(&app, asks_more);
    assert_eq!(answer.status(), StatusCode::FORBIDDEN);
    assert_eq!(kind(&answer), "preflight");
    assert!(!answer.headers().contains_key("access-control-allow-origin"));
    assert_eq!(
        answer.headers()["vary"],
        "origin, access-control-request-method, access-control-request-headers"
    );
    let deletes = request(
        Method::OPTIONS,
        &[host, origin, ("access-control-request-method", "DELETE")],
    );
    assert_eq!(answered(&app, deletes).status(), StatusCode::FORBIDDEN);
    assert_eq!(ran.load(Ordering::SeqCst), 0);

    let options = request(Method::OPTIONS, &[host, origin]);
    assert_eq!(answered(&app, options).status(), StatusCode::OK);
    assert_eq!(ran.load(Ordering::SeqCst), 1);
}

#[test]
fn every_answer_to_a_page_let_in_says_it_may_read_it_a_refusal_among_them() {
    let app = App::new(()).cors(cors().headers([AUTHORIZATION]));
    let answer = answered(
        &app,
        request(Method::GET, &[("origin", "https://app.example")]),
    );
    assert_eq!(answer.status(), StatusCode::NOT_FOUND);
    let headers = answer.headers();
    assert_eq!(
        headers["access-control-allow-origin"],
        "https://app.example"
    );
    assert_eq!(headers["access-control-expose-headers"], "retry-after");
    assert_eq!(headers["vary"], "origin");
    let answer = answered(
        &app,
        request(Method::GET, &[("origin", "https://evil.example")]),
    );
    assert!(!answer.headers().contains_key("access-control-allow-origin"));
    assert_eq!(answer.headers()["vary"], "origin");
}

#[test]
fn a_target_whose_host_says_nothing_agreed_is_judged_as_the_host_says() {
    let ran = Arc::new(AtomicUsize::new(0));
    let app = notes(&ran).listening(listening());
    let sent = |target: &str, hosts: &[&str]| {
        let mut request = Request::get(target);
        for host in hosts {
            request = request.header("host", *host);
        }
        answered(&app, request.body(Vec::new()).unwrap()).status()
    };
    // A `Host` missing or sent twice is the listening's to refuse.
    let absolute = "https://notes.example/notes";
    assert_eq!(sent(absolute, &[]), StatusCode::MISDIRECTED_REQUEST);
    let twice = ["notes.example", "notes.example"];
    assert_eq!(sent(absolute, &twice), StatusCode::MISDIRECTED_REQUEST);
    // A `Host` that names no authority agrees with no target.
    assert_eq!(
        sent(absolute, &["notes example"]),
        StatusCode::MISDIRECTED_REQUEST
    );
    // A scheme of no default port leaves the ports as they are written.
    let other = "wss://notes.example/notes";
    assert_eq!(sent(other, &["notes.example"]), StatusCode::OK);
    let ported = "wss://notes.example:443/notes";
    assert_eq!(
        sent(ported, &["notes.example"]),
        StatusCode::MISDIRECTED_REQUEST
    );
    assert_eq!(ran.load(Ordering::SeqCst), 1);
}

#[test]
fn a_request_refused_past_the_router_carries_what_its_cors_says_of_it() {
    let app = App::new(()).cors(cors());
    let (head, ()) = Request::get("/notes")
        .header("origin", "https://app.example")
        .body(())
        .unwrap()
        .into_parts();
    let refused = app.refuse(&head, crate::Refusal::NotFound);
    assert_eq!(refused.status(), StatusCode::NOT_FOUND);
    assert_eq!(
        refused.headers()["access-control-allow-origin"],
        "https://app.example"
    );
    assert_eq!(refused.headers()["vary"], "origin");
}

/// The rate limits, which hold a request in a store.
#[cfg(feature = "limit")]
mod limits {
    use std::sync::Mutex;
    use std::task::Poll;
    use std::time::Duration;

    use lunarlight_log::Line;
    use lunarlight_port::poll_once;
    use lunarlight_store::{
        Kv, Limit, Limiter, Pair, Rate, Stamped, StoreError, Versionstamp, Window,
    };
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

        async fn delete_if(
            &self,
            key: &[String],
            expected: Versionstamp,
        ) -> Result<bool, StoreError> {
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

        async fn delete_if(
            &self,
            key: &[String],
            expected: Versionstamp,
        ) -> Result<bool, StoreError> {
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
        let limits =
            kept.limits()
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
            let limits =
                RateLimits::new(limiter).limit(per_second("everyone", 100), fails, everyone());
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
        let Poll::Ready(written) = poll_once(kept.kv.set_if(&key, b"no bucket".to_vec(), None))
        else {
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
}

#[test]
fn a_handler_takes_the_client_its_host_put_beside_the_request() {
    let app = App::new(())
        .get("/notes", |peer: Option<Peer>| async move {
            peer.map_or_else(|| "nobody".to_owned(), Peer::subject)
        })
        .unwrap();
    let answer = answered(&app, from(request(Method::GET, &[]), [192, 0, 2, 7]));
    assert_eq!(answer.body(), b"192.0.2.7");
    let answer = answered(&app, request(Method::GET, &[]));
    assert_eq!(answer.body(), b"nobody");
}
