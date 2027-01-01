mod held;
mod read;
mod waiting;

use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use http::header::RETRY_AFTER;
use http::request::Parts;
use http::{HeaderValue, Method, Request};
use lunarlight_http::Nonce;
use lunarlight_log::Line;
use lunarlight_testkit::{FakeKv, FakeRandom, StoppedClock};

use super::kept::{LEFT_OUT, read};
use super::*;
use crate::answer::Answer;
use crate::testing::{answered, kind, unwired};
use crate::{Admission, App, Body, Group, Need, RouteError};

/// How long the tests' work is thought to be under way.
const WORKING: Duration = Duration::from_mins(1);

/// The store, the clock and the count of the work the tests' application
/// does.
#[derive(Clone, Default)]
struct Bench {
    kv: Arc<FakeKv>,
    clock: Arc<StoppedClock>,
    done: Arc<AtomicUsize>,
}

impl Bench {
    /// Keys kept on the bench, each the key of whom `x-account` names, as
    /// an admission would.
    fn idempotent(&self) -> Idempotent {
        self.process(1)
    }

    /// The same of a process of its own, whose random bytes `seed` tells from
    /// another's.
    fn process(&self, seed: u64) -> Idempotent {
        let keys = vec!["once".to_owned()];
        let (kv, clock) = (Arc::clone(&self.kv), Arc::clone(&self.clock));
        let once = Once::new(kv, clock, FakeRandom::seeded(seed), keys);
        Idempotent::new(once.working(WORKING), |Account(name): Account| name)
    }

    /// An application whose `/work` is answered by `answer`, told how often
    /// the work was done with it, and held to `idempotent`.
    fn app<A: Answer + Send + 'static>(
        &self,
        idempotent: Idempotent,
        answer: impl Fn(usize) -> A + Send + Sync + 'static,
    ) -> App<()> {
        let done = Arc::clone(&self.done);
        let answer = Arc::new(answer);
        let work = move || {
            let times = done.fetch_add(1, Ordering::SeqCst).saturating_add(1);
            std::future::ready(answer(times))
        };
        let group = Group::new("/work").idempotent(idempotent);
        let app = App::new(()).random(FakeRandom::seeded(2));
        app.group(group, |app| {
            let app = app.post("", work.clone())?.patch("", work.clone())?;
            let app = app.put("", work.clone())?.delete("", work.clone())?;
            app.get("", work.clone())?.post("/{id}", work)
        })
        .unwrap()
    }

    /// How often the work was done.
    fn times(&self) -> usize {
        self.done.load(Ordering::SeqCst)
    }
}

/// The account a request is sent by: the tests read it from a header, and
/// say that [`Accounts`] gives it.
struct Account(Option<String>);

/// The admission an application has for its accounts.
struct Accounts;

impl Admission for Accounts {
    fn admit(&self, _: &mut Parts) -> impl Future<Output = ()> + Send {
        std::future::ready(())
    }
}

impl<C> Extract<C> for Account {
    type Refused = StatusCode;

    fn wiring() -> Wiring {
        Wiring::of(Need::admission::<Accounts>("an account", "`Accounts`"))
    }

    /// An account of no name is one of nobody's.
    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, StatusCode> {
        let account = incoming.headers().get("x-account");
        let account = account.ok_or(StatusCode::UNAUTHORIZED)?;
        let named = account.to_str().ok().filter(|name| !name.is_empty());
        Ok(Self(named.map(str::to_owned)))
    }
}

/// A request of `method` to `target` with `body`, of the account `7`, with
/// `keys`.
fn sending(method: Method, target: &str, keys: &[&str], body: &str) -> Request<Vec<u8>> {
    let mut request = Request::builder().method(method).uri(target);
    request = request.header("x-account", "7");
    for key in keys {
        request = request.header(HEADER, key.as_bytes());
    }
    request.body(body.as_bytes().to_vec()).unwrap()
}

/// The payment every test sends: a `POST` with the key `a`.
fn payment() -> Request<Vec<u8>> {
    sending(Method::POST, "/work", &["a"], "5 EUR")
}

/// The status and the kind of the refusal `answer` is.
fn refusal(answer: &Response) -> (u16, String) {
    (answer.status().as_u16(), kind(answer))
}

/// What the refusal of `kind` with `status` is, as [`refusal`] answers it.
fn refused(status: u16, kind: &str) -> (u16, String) {
    (status, format!("idempotency_key_{kind}"))
}

#[test]
fn a_request_sent_again_is_answered_as_the_first_and_carried_out_once() {
    let bench = Bench::default();
    let app = bench.app(bench.idempotent(), |times| {
        let mut answer = Response::new(format!("receipt {times}\n\n\u{e9}").into_bytes());
        *answer.status_mut() = StatusCode::CREATED;
        let headers = answer.headers_mut();
        for (name, value) in [
            ("location", "/work/1:2"),
            ("x-note", "one"),
            ("x-note", "two"),
            ("set-cookie", "receipt=1"),
            ("connection", "x-hop"),
            ("content-length", "13"),
            ("date", "Thu, 01 Jan 1970 00:00:00 GMT"),
            ("trailer", "x-sum"),
            ("transfer-encoding", "chunked"),
            ("upgrade", "none"),
        ] {
            headers.append(name, HeaderValue::from_static(value));
        }
        let mut token = HeaderValue::from_static("hunter2");
        token.set_sensitive(true);
        headers.insert("x-token", token);
        headers.insert("x-raw", HeaderValue::from_bytes(b"caf\xe9").unwrap());
        answer
    });
    let first = answered(&app, payment());
    assert_eq!(first.headers()["set-cookie"], "receipt=1");
    assert_eq!(first.headers()["x-token"], "hunter2");
    let again = answered(&app, payment());
    assert_eq!(bench.times(), 1);
    assert_eq!(again.status(), StatusCode::CREATED);
    assert_eq!(again.body(), first.body());
    assert_eq!(again.headers()["location"], "/work/1:2");
    assert_eq!(again.headers()["x-raw"].as_bytes(), b"caf\xe9");
    let notes: Vec<_> = again.headers().get_all("x-note").iter().collect();
    assert_eq!(notes, ["one", "two"]);
    for name in LEFT_OUT.into_iter().chain(["x-token"]) {
        assert!(first.headers().contains_key(name), "{name}");
        assert!(!again.headers().contains_key(name), "{name}");
    }
    // What the pipeline writes is each answer's own.
    let id = |answer: &Response| answer.headers()["x-request-id"].clone();
    assert_ne!(id(&first), id(&again));
    // Another key is another request.
    answered(&app, sending(Method::POST, "/work", &["b"], "5 EUR"));
    assert_eq!(bench.times(), 2);
}

#[test]
fn a_change_with_no_key_or_one_that_cannot_be_read_is_not_carried_out() {
    let bench = Bench::default();
    let app = bench.app(bench.idempotent(), |_| "done");
    for method in [Method::POST, Method::PATCH] {
        let answer = answered(&app, sending(method.clone(), "/work", &[], ""));
        assert_eq!(refusal(&answer), refused(400, "missing"));
        let unread: [&[&str]; 4] = [&["a", "a"], &[""], &["\"a"], &["caf\u{e9}"]];
        for keys in unread {
            let answer = answered(&app, sending(method.clone(), "/work", keys, ""));
            assert_eq!(refusal(&answer), refused(400, "unread"), "{keys:?}");
        }
    }
    assert_eq!(bench.times(), 0);
    // The key is what is quoted, as the draft writes it, or bare.
    answered(&app, payment());
    answered(&app, sending(Method::POST, "/work", &["\"a\""], "5 EUR"));
    assert_eq!(bench.times(), 1);
}

#[test]
fn a_method_that_is_sent_again_with_no_harm_is_asked_for_no_key() {
    let bench = Bench::default();
    let app = bench.app(bench.idempotent(), |_| "done");
    for method in [Method::GET, Method::HEAD, Method::PUT, Method::DELETE] {
        let any: [&[&str]; 4] = [&[], &["a"], &["a"], &["a", "b"]];
        for keys in any {
            let answer = answered(&app, sending(method.clone(), "/work", keys, ""));
            assert_eq!(answer.status(), StatusCode::OK, "{method}");
        }
    }
    assert_eq!(bench.times(), 16);
}

#[test]
fn a_group_whose_keys_are_optional_carries_out_a_change_without_one_each_time() {
    let bench = Bench::default();
    let app = bench.app(bench.idempotent().optional(), |_| "done");
    for times in 1..=2 {
        answered(&app, sending(Method::POST, "/work", &[], ""));
        assert_eq!(bench.times(), times);
    }
    let unread = answered(&app, sending(Method::POST, "/work", &["\"a"], ""));
    assert_eq!(refusal(&unread), refused(400, "unread"));
    for _ in 0..2 {
        answered(&app, payment());
        assert_eq!(bench.times(), 3);
    }
}

#[test]
fn a_key_used_for_another_request_is_refused_and_the_first_answer_is_not_said() {
    let bench = Bench::default();
    let app = bench.app(bench.idempotent(), |_| "done");
    answered(&app, payment());
    for (method, target, body) in [
        (Method::PATCH, "/work", "5 EUR"),
        (Method::POST, "/work/1", "5 EUR"),
        (Method::POST, "/work?", "5 EUR"),
        (Method::POST, "/work?a=1", "5 EUR"),
        (Method::POST, "/work", "6 EUR"),
    ] {
        let other = answered(&app, sending(method, target, &["a"], body));
        assert_eq!(refusal(&other), refused(422, "reused"), "{target} {body}");
    }
    assert_eq!(bench.times(), 1);
}

#[test]
fn a_key_is_whose_it_is_and_nobody_s_is_refused() {
    let bench = Bench::default();
    let app = bench.app(bench.idempotent(), |times| times.to_string());
    let by = |account: Option<&'static str>| {
        let mut request = payment();
        request.headers_mut().remove("x-account");
        if let Some(account) = account {
            let account = HeaderValue::from_static(account);
            request.headers_mut().insert("x-account", account);
        }
        answered(&app, request)
    };
    assert_eq!(by(Some("7")).body(), b"1");
    assert_eq!(by(Some("8")).body(), b"2");
    assert_eq!(by(Some("7")).body(), b"1");
    assert_eq!(refusal(&by(Some(""))), refused(403, "callerless"));
    assert_eq!(by(None).status(), StatusCode::UNAUTHORIZED);
    assert_eq!(bench.times(), 2);
}

#[test]
fn a_route_whose_caller_nothing_finds_does_not_start() {
    let bench = Bench::default();
    // The routes that need no key need no caller either.
    let lacking = [
        "POST /work takes an account, which `Accounts` gives",
        "PATCH /work takes an account, which `Accounts` gives",
        "POST /work/{id} takes an account, which `Accounts` gives",
    ];
    let app = bench.app(bench.idempotent(), |_| "done");
    assert_eq!(unwired(app), lacking);
    let app = bench.app(bench.idempotent(), |_| "done");
    let app = app.admitting(Accounts);
    assert_eq!(unwired(app), Vec::<String>::new());
}

#[test]
fn an_application_says_which_of_its_routes_are_asked_with_a_key_by_their_whole_template() {
    let bench = Bench::default();
    let fine = || async { "fine" };
    let own = Group::new("/later").idempotent(bench.idempotent().optional());
    let app = App::new(())
        .group(Group::new("/work").idempotent(bench.idempotent()), |app| {
            app.post("/{id}", fine)?
                .put("/{id}", fine)?
                .group(own, |app| app.patch("", fine))
        })
        .unwrap()
        .post("/plain", fine)
        .unwrap();
    let said = |method: Method, template: &str| app.keyed(&method, template);
    assert_eq!(said(Method::POST, "/work/{id}"), Some(Keyed::Required));
    assert_eq!(said(Method::PATCH, "/work/later"), Some(Keyed::Optional));
    assert_eq!(said(Method::PUT, "/work/{id}"), None);
    assert_eq!(said(Method::PATCH, "/work/{id}"), None);
    assert_eq!(said(Method::POST, "/{id}"), None);
    assert_eq!(said(Method::POST, "/plain"), None);
}

/// A key's caller found by what is made once as the route is added.
struct Prefixed(String);

impl<C> Extract<C> for Prefixed {
    type Refused = StatusCode;

    fn wiring() -> Wiring {
        Wiring::nothing().keeping("account")
    }

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, StatusCode> {
        let prefix = incoming.extensions().get::<&str>().copied();
        prefix
            .map(|prefix| Self(prefix.to_owned()))
            .ok_or(StatusCode::INTERNAL_SERVER_ERROR)
    }
}

#[test]
fn a_caller_is_given_what_its_route_keeps_for_it() {
    let once = Once::new(
        FakeKv::default(),
        StoppedClock::default(),
        FakeRandom::seeded(1),
        Vec::new(),
    );
    let idempotent = Idempotent::new(once, |Prefixed(name): Prefixed| Some(name));
    let group = Group::new("/work").idempotent(idempotent);
    let app = App::new(()).group(group, |app| app.post("", || async { "done" }));
    assert_eq!(answered(&app.unwrap(), payment()).body(), b"done");
}

#[test]
fn a_failure_holds_the_key_and_a_refusal_frees_it() {
    // What the first is answered, and what the same request then is.
    let held = |status: StatusCode, rolling: bool| {
        let bench = Bench::default();
        let mut idempotent = bench.idempotent();
        if rolling {
            idempotent = idempotent.rolling_back();
        }
        let app = bench.app(idempotent, move |_| status);
        assert_eq!(answered(&app, payment()).status(), status);
        let again = answered(&app, payment());
        let freed = bench.times() == 2;
        assert_eq!(freed, again.status() == status);
        if !freed {
            assert_eq!(refusal(&again), refused(409, "unsettled"));
        }
        !freed
    };
    for failed in [
        StatusCode::INTERNAL_SERVER_ERROR,
        StatusCode::SERVICE_UNAVAILABLE,
    ] {
        assert!(held(failed, false));
        assert!(!held(failed, true));
    }
    for rolling in [true, false] {
        assert!(!held(StatusCode::UNPROCESSABLE_ENTITY, rolling));
    }
    // One that says nothing of what was done holds it, however it is told.
    assert!(held(StatusCode::CONTINUE, true));
}

#[test]
fn a_refusal_of_the_application_s_own_is_read_by_its_status() {
    for (refusal, times) in [(Refusal::NotFound, 2), (Refusal::Unwritten, 1)] {
        let bench = Bench::default();
        let app = bench.app(bench.idempotent(), move |_| refusal.clone());
        answered(&app, payment());
        answered(&app, payment());
        assert_eq!(bench.times(), times);
    }
}

#[cfg(feature = "problem")]
#[test]
fn a_problem_of_the_application_s_is_read_by_its_code_s_status() {
    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        SHIPPED = "ACME-1" { status: 409, title: "Shipped", docs: "It has shipped." },
        CLOSED = "ACME-2" { status: 503, title: "Closed", docs: "It opens at eight." },
    }

    for (code, times) in [(SHIPPED, 2), (CLOSED, 1)] {
        let bench = Bench::default();
        let app = bench.app(bench.idempotent(), move |_| {
            lunarlight_problem::Problem::new(code, "It is not.", "Nothing was.", "Ask again.")
        });
        answered(&app, payment());
        answered(&app, payment());
        assert_eq!(bench.times(), times);
    }
}

#[test]
fn a_redirect_is_given_again() {
    let bench = Bench::default();
    let app = bench.app(bench.idempotent(), |_| StatusCode::SEE_OTHER);
    for _ in 0..2 {
        let answer = answered(&app, payment());
        assert_eq!(answer.status(), StatusCode::SEE_OTHER);
    }
    assert_eq!(bench.times(), 1);
}

#[test]
fn an_answer_that_is_not_to_be_given_twice_is_not_and_the_work_is_done_once() {
    let saying = |kept: Option<&'static [u8]>| {
        let bench = Bench::default();
        let app = bench.app(bench.idempotent(), move |_| {
            let mut answer = Response::new(b"the key is hunter2".to_vec());
            if let Some(kept) = kept {
                let kept = HeaderValue::from_bytes(kept).unwrap();
                answer.headers_mut().insert(CACHE_CONTROL, kept);
            }
            answer
        });
        assert_eq!(answered(&app, payment()).status(), StatusCode::OK);
        let again = answered(&app, payment());
        assert_eq!(bench.times(), 1);
        (again.status() != StatusCode::OK).then(|| refusal(&again))
    };
    let unkept = Some(refused(409, "unkept"));
    assert_eq!(saying(Some(b"private, no-store")), unkept);
    assert_eq!(saying(Some(b"whatever=\xff")), unkept);
    assert_eq!(saying(Some(b"private, no-cache")), None);
    assert_eq!(saying(None), None);
}

#[test]
fn an_answer_too_long_or_with_a_nonce_is_not_given_again() {
    let bench = Bench::default();
    let app = bench.app(bench.idempotent(), |_| vec![b'a'; 70_000]);
    assert_eq!(answered(&app, payment()).body().len(), 70_000);
    assert_eq!(refusal(&answered(&app, payment())), refused(409, "unkept"));

    let bench = Bench::default();
    let group = Group::new("/work").idempotent(bench.idempotent());
    let page = |nonce: Nonce| async move { nonce.as_str().to_owned() };
    let app = App::new(()).random(FakeRandom::seeded(2));
    let app = app.group(group, |app| app.post("", page)).unwrap();
    assert_eq!(answered(&app, payment()).status(), StatusCode::OK);
    assert_eq!(refusal(&answered(&app, payment())), refused(409, "unkept"));
}

#[test]
fn a_request_dropped_under_way_is_busy_and_then_held() {
    let bench = Bench::default();
    let group = Group::new("/work").idempotent(bench.idempotent().rolling_back());
    let never = || std::future::pending::<&'static str>();
    let app = App::new(())
        .group(group, |app| app.post("", never))
        .unwrap();
    assert!(lunarlight_testkit::answered(app.answer(payment())).is_err());
    bench.clock.advance(Duration::from_millis(1));
    let busy = answered(&app, payment());
    assert_eq!(refusal(&busy), refused(409, "busy"));
    assert_eq!(busy.headers()[RETRY_AFTER], "60");
    bench.clock.advance(WORKING);
    let held = answered(&app, payment());
    assert_eq!(refusal(&held), refused(409, "unsettled"));
    assert!(!held.headers().contains_key(RETRY_AFTER));
}

#[test]
fn a_store_that_fails_has_nothing_done_and_the_log_says_why() {
    let bench = Bench::default();
    let (lines, sink) = crate::log::kept();
    let app = bench
        .app(bench.idempotent(), |_| "done")
        .log(move |line: &Line| sink.write(line));
    bench
        .kv
        .fail_next(StoreError::unavailable("the disk is gone"));
    let down = answered(&app, payment());
    assert_eq!(refusal(&down), refused(503, "unavailable"));
    assert!(!String::from_utf8_lossy(down.body()).contains("disk"));
    assert_eq!(bench.times(), 0);
    let logged = |says: &str| {
        let lines = lines.lock().unwrap();
        lines.iter().any(|line| line.text().contains(says))
    };
    assert!(logged("could not be looked up") && logged("the disk is gone"));
    assert_eq!(answered(&app, payment()).body(), b"done");
}

#[test]
fn an_answer_the_store_did_not_take_is_still_given_and_its_key_is_held() {
    let bench = Bench::default();
    let (lines, sink) = crate::log::kept();
    let kv = Arc::clone(&bench.kv);
    let app = bench.app(bench.idempotent(), move |_| {
        kv.fail_next(StoreError::unavailable("the disk is gone"));
        "done"
    });
    let app = app.log(move |line: &Line| sink.write(line));
    assert_eq!(answered(&app, payment()).body(), b"done");
    let said = |says: &str| {
        let lines = lines.lock().unwrap();
        lines.iter().any(|line| line.text().contains(says))
    };
    assert!(said("so it is held until it ends"));
    assert_eq!(refusal(&answered(&app, payment())), refused(409, "busy"));
    assert_eq!(bench.times(), 1);
}

#[test]
fn a_key_that_ended_before_its_answer_is_said_in_the_log() {
    let bench = Bench::default();
    let (lines, sink) = crate::log::kept();
    let kv = Arc::clone(&bench.kv);
    let app = bench.app(bench.idempotent(), move |_| {
        // Another's sweep, as though the work took longer than a day.
        let swept = lunarlight_testkit::answered(async {
            for pair in kv.list(&[]).await.unwrap() {
                let held = kv.get(&pair.key).await.unwrap().unwrap();
                kv.delete_if(&pair.key, held.versionstamp).await.unwrap();
            }
        });
        swept.unwrap();
        "done"
    });
    let app = app.log(move |line: &Line| sink.write(line));
    assert_eq!(answered(&app, payment()).body(), b"done");
    let lines = lines.lock().unwrap();
    let ended = "ended before its request was answered";
    assert!(lines.iter().any(|line| line.text().contains(ended)));
}

#[test]
fn an_answer_kept_that_cannot_be_read_is_not_made_up() {
    let read_whole =
        |bytes: &[u8]| read(bytes).map(|answer| (answer.status().as_u16(), answer.into_body()));
    assert_eq!(read_whole(b"200\na:b\n\nc"), Some((200, b"c".to_vec())));
    assert_eq!(read_whole(b"204\n\n"), Some((204, Vec::new())));
    for bytes in [
        &b""[..],
        b"200",
        b"200\na:b",
        b"20\n\n",
        b"200\nab\n\n",
        b"200\na b:c\n\n",
        b"200\na:\x00\n\n",
    ] {
        assert_eq!(read_whole(bytes), None, "{bytes:?}");
    }
    let Outcome::Refused(refusal) = again(Begun::Answered(b"none".to_vec())).0 else {
        panic!("what cannot be read is refused");
    };
    assert_eq!(refusal, Refusal::from(IdempotencyRefused::Unkept));
}

#[test]
fn it_is_asked_once_every_group_let_the_request_past() {
    let bench = Bench::default();
    let open = Arc::new(Mutex::new(true));
    let let_in = Arc::clone(&open);
    let guard = move |_: &Parts| {
        if *let_in.lock().unwrap() {
            Ok(())
        } else {
            Err(Refusal::NotFound)
        }
    };
    let done = Arc::clone(&bench.done);
    let pay = move |_: Body| {
        done.fetch_add(1, Ordering::SeqCst);
        std::future::ready("paid")
    };
    let app = App::new(())
        .group(Group::new("").idempotent(bench.idempotent()), |app| {
            app.group(Group::new("/work").guard(guard), |app| app.post("", pay))
        })
        .unwrap();
    assert_eq!(answered(&app, payment()).body(), b"paid");
    // The guard refuses who may no longer have the answer, though the key
    // is theirs.
    *open.lock().unwrap() = false;
    let answer = answered(&app, payment());
    assert_eq!(kind(&answer), "not_found");
    *open.lock().unwrap() = true;
    assert_eq!(answered(&app, payment()).body(), b"paid");
    assert_eq!(bench.times(), 1);
}

#[test]
fn a_group_inside_another_is_held_by_its_own_alone() {
    let (outer, inner) = (Bench::default(), Bench::default());
    let group = Group::new("").idempotent(outer.idempotent());
    let own = Group::new("/work").idempotent(inner.idempotent().optional());
    let app = App::new(())
        .group(group, |app| {
            app.post("/plain", || async { "plain" })?
                .group(own, |app| app.post("", || async { "own" }))
        })
        .unwrap();
    for _ in 0..2 {
        assert_eq!(answered(&app, payment()).body(), b"own");
    }
    let kept = |bench: &Bench| {
        let listed = lunarlight_testkit::answered(bench.kv.list(&[]));
        listed.unwrap().unwrap().len()
    };
    assert_eq!((kept(&outer), kept(&inner)), (0, 1));
    let keyless = answered(&app, sending(Method::POST, "/work", &[], ""));
    assert_eq!(keyless.body(), b"own");
    let keyless = answered(&app, sending(Method::POST, "/plain", &[], ""));
    assert_eq!(refusal(&keyless), refused(400, "missing"));
}

#[cfg(any(feature = "sse", feature = "socket"))]
#[test]
fn a_route_that_holds_a_connection_is_refused_inside() {
    let bench = Bench::default();
    let news = || std::future::ready("news");
    let written = "/news".to_owned();
    let refused = RouteError::Streamed { written };
    #[cfg(feature = "sse")]
    {
        let group = Group::new("/work").idempotent(bench.idempotent());
        let inside = App::new(()).group(group, |app| app.events("/news", news));
        assert_eq!(inside.err(), Some(refused.clone()));
        let beside = App::new(()).group("/work", |app| app.events("/news", news));
        assert!(beside.is_ok());
    }
    #[cfg(feature = "socket")]
    {
        let group = Group::new("/work").idempotent(bench.idempotent());
        let inside = App::new(()).group(group, |app| app.socket("/news", news));
        assert_eq!(inside.err(), Some(refused));
    }
}

#[test]
fn each_refusal_says_what_happened_and_what_to_do() {
    let wait = Duration::ZERO;
    let every = [
        IdempotencyRefused::Missing,
        IdempotencyRefused::Unread,
        IdempotencyRefused::Callerless,
        IdempotencyRefused::Reused,
        IdempotencyRefused::Busy { wait },
        IdempotencyRefused::Unsettled,
        IdempotencyRefused::Unkept,
        IdempotencyRefused::Broken,
        IdempotencyRefused::Full,
        IdempotencyRefused::Unavailable,
    ];
    let mut sentences = Vec::new();
    for refused in every {
        let Refusal::Feature { refused: feature } = Refusal::from(refused) else {
            panic!("it is a feature's refusal");
        };
        assert_eq!(feature.refused::<IdempotencyRefused>(), Some(&refused));
        assert_eq!(feature.kind(), refused.kind());
        assert_eq!(feature.status(), refused.status());
        assert_eq!(feature.sentences(), Some(&refused.sentences()));
        for said in feature.explanation() {
            assert!(said.ends_with('.'), "{said}");
        }
        let sentence = refused.to_string();
        assert!(sentence.contains("key"), "{sentence}");
        sentences.push(sentence);
    }
    let count = sentences.len();
    sentences.sort_unstable();
    sentences.dedup();
    assert_eq!(sentences.len(), count, "each has a sentence of its own");
}

#[test]
fn it_shows_what_it_lets_past_alone() {
    let bench = Bench::default();
    let idempotent = bench.idempotent().optional();
    let shown =
        "Idempotent { optional: true, rolls_back: false, finishing: false, waiting: 0ns, .. }";
    assert_eq!(format!("{idempotent:?}"), shown);
    let group = Group::new("/work").idempotent(idempotent);
    let group = format!("{group:?}");
    assert!(group.contains(&format!("idempotent: {shown}")), "{group}");
}

#[cfg(feature = "compression")]
#[test]
fn what_is_kept_is_the_plain_answer_and_one_given_again_is_never_packed() {
    let bench = Bench::default();
    let app = bench.app(bench.idempotent(), |_| {
        crate::Packed::holding_no_secret("paid ".repeat(300))
    });
    let packing = || {
        let mut request = payment();
        let takes = HeaderValue::from_static("gzip");
        request.headers_mut().insert("accept-encoding", takes);
        request
    };
    let first = answered(&app, packing());
    assert_eq!(first.headers()["content-encoding"], "gzip");
    let again = answered(&app, packing());
    assert_eq!(bench.times(), 1);
    assert!(!again.headers().contains_key("content-encoding"));
    assert_eq!(again.body(), "paid ".repeat(300).as_bytes());
}

#[test]
fn a_route_held_to_its_keys_neither_reads_nor_writes_piece_by_piece() {
    let bench = Bench::default();
    let work = |_: crate::BodyStream, _: crate::AnswerStream| async {};
    let app = App::new(())
        .random(FakeRandom::seeded(2))
        .group(Group::new("/work").idempotent(bench.idempotent()), |app| {
            app.post("", work)?.get("", work)
        })
        .unwrap();
    let started = lunarlight_testkit::answered(app.start(crate::Runs::nothing().streams()));
    let Err(crate::StartError::Unwired { unwired }) = started.unwrap() else {
        panic!("a request answered once is read and answered whole");
    };
    let said: Vec<String> = unwired.iter().map(ToString::to_string).collect();
    let needs = said.iter().filter(|said| said.contains("piece by piece"));
    let needs: Vec<&str> = needs.map(String::as_str).collect();
    assert_eq!(
        needs,
        [
            "POST /work takes its body piece by piece beside the fingerprint of an \
             `Idempotency-Key`, which needs it whole",
            "POST /work takes an answer written piece by piece beside an answer given \
             again, which needs it whole",
        ]
    );
}

#[test]
fn a_route_held_to_its_keys_is_handed_no_means_to_stream() {
    let bench = Bench::default();
    let work = |answer: Option<crate::AnswerStream>| async move {
        if answer.is_some() {
            "streamed"
        } else {
            "whole"
        }
    };
    let app = App::new(())
        .random(FakeRandom::seeded(2))
        .admitting(Accounts)
        .group(Group::new("/work").idempotent(bench.idempotent()), |app| {
            app.post("", work)
        })
        .unwrap()
        .post("/free", work)
        .unwrap();
    let started = lunarlight_testkit::answered(app.start(crate::Runs::nothing().streams()));
    let app = started.unwrap().unwrap();
    assert_eq!(answered(&app, payment()).body(), b"whole");
    let free = sending(Method::POST, "/free", &[], "");
    assert_eq!(answered(&app, free).body(), b"streamed");
}
