use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use http::request::Builder;
use http::{HeaderMap, Method, StatusCode};
use lunarlight_testkit::{StoppedTimer, answered};

use super::*;
use crate::answer::Response;
use crate::before::Before;
use crate::stream::read::{BodySource, BodyStream};
use crate::testing::{Counting, beside, kind};
use crate::wiring::Need;
use crate::{Admission, Body, Limits, Refusal, Runs, StartError, StreamBounds, Unread};

/// Who a request was found to be sent by.
#[derive(Clone)]
struct Sender;

/// The tests' admission, which finds a sender where the request names one,
/// and how often it was asked.
struct Senders(Arc<AtomicUsize>);

impl Admission for Senders {
    fn admit(&self, request: &mut Parts) -> impl Future<Output = ()> + Send {
        self.0.fetch_add(1, Ordering::SeqCst);
        assert!(!request.headers.contains_key("x-broken"), "a broken store");
        if request.headers.contains_key("x-sender") {
            request.extensions.insert(Sender);
        }
        std::future::ready(())
    }
}

impl<C> Extract<C> for Sender {
    type Refused = (StatusCode, &'static str);

    fn wiring() -> Wiring {
        Wiring::of(Need::admission::<Senders>("a sender", "`Senders`"))
    }

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, Self::Refused> {
        beside(incoming).map_err(|_| (StatusCode::UNAUTHORIZED, "who are you?"))
    }
}

/// What the other admission, which nothing asks for before a route is looked
/// for, is asked for by, and that it ran.
struct Other;

impl<C> Extract<C> for Other {
    type Refused = StatusCode;

    fn wiring() -> Wiring {
        Wiring::of(Need::admission::<Counting>("another", "`Counting`"))
    }

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, StatusCode> {
        let need = Need::admission::<Counting>("another", "`Counting`");
        if need.is_unasked(incoming.extensions()) {
            return Err(StatusCode::INTERNAL_SERVER_ERROR);
        }
        Ok(Self)
    }
}

/// How often each admission of an application was asked.
#[derive(Default)]
struct Counted {
    senders: Arc<AtomicUsize>,
    others: Arc<AtomicUsize>,
}

impl Counted {
    /// How often each was, since it was last asked.
    fn taken(&self) -> (usize, usize) {
        let taken = |count: &AtomicUsize| count.swap(0, Ordering::SeqCst);
        (taken(&self.senders), taken(&self.others))
    }
}

/// An application that asks who sent each request first, but of those to
/// `/open` and below it, reads four bytes of a body, and as many of one that
/// goes by in pieces as sixteen.
fn app(counted: &Counted) -> App<()> {
    let bounds = StreamBounds::new(16, Duration::from_secs(1));
    App::new(())
        .limits(Limits::new().body(4).reading(bounds))
        .admitting(Senders(Arc::clone(&counted.senders)))
        .admitting(Counting(Arc::clone(&counted.others)))
        .admitting_first::<Sender>(&["/open", "/open/{page}"])
        .unwrap()
        .get("/open", || async { "open" })
        .unwrap()
        .get("/mine", |_: Sender, _: Other| async { "mine" })
        .unwrap()
        .get("/plain", || async { "plain" })
        .unwrap()
        .post("/echo", |body: Body| async move { body.into_vec() })
        .unwrap()
        .post("/pieces", |body: BodyStream| async move {
            body.read().to_string()
        })
        .unwrap()
}

/// The answer of `app` to `request` with `body`.
fn asked(app: &App<()>, request: Builder, body: &[u8]) -> Response {
    answered(app.answer(request.body(body.to_vec()).unwrap())).unwrap()
}

/// What of `answer` a client reads, but for the request's id.
fn told(answer: &Response) -> (StatusCode, HeaderMap, Vec<u8>) {
    let mut headers = answer.headers().clone();
    headers.remove("x-request-id");
    (answer.status(), headers, answer.body().clone())
}

#[test]
fn a_stranger_is_told_the_same_of_every_path_and_method() {
    let app = app(&Counted::default());
    let nowhere = asked(&app, Request::get("/nowhere"), b"");
    assert_eq!(nowhere.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(nowhere.body(), b"who are you?");
    for (method, path) in [
        (Method::GET, "/mine"),
        (Method::GET, "/plain"),
        (Method::DELETE, "/plain"),
        (Method::OPTIONS, "/plain"),
        (Method::POST, "/echo"),
        (Method::POST, "/pieces"),
        (Method::GET, "/plain/../open"),
    ] {
        let request = Request::builder().method(&method).uri(path);
        let answer = asked(&app, request, b"");
        assert_eq!(told(&answer), told(&nowhere), "{method} {path}");
    }
}

#[test]
fn a_stranger_s_long_body_says_nothing_of_its_route() {
    let app = app(&Counted::default());
    for path in ["/nowhere", "/echo", "/pieces"] {
        let answer = asked(&app, Request::post(path), b"12345");
        assert_eq!(answer.status(), StatusCode::UNAUTHORIZED, "{path}");
        let announced = Request::post(path).header("content-length", "99");
        let answer = asked(&app, announced, b"");
        assert_eq!(answer.status(), StatusCode::UNAUTHORIZED, "{path}");
    }
    let known = |path: &str| Request::post(path).header("x-sender", "1");
    for (path, length) in [("/nowhere", "5"), ("/echo", "5"), ("/pieces", "17")] {
        let answer = asked(&app, known(path).header("content-length", length), b"");
        assert_eq!(answer.status(), StatusCode::PAYLOAD_TOO_LARGE, "{path}");
    }
    assert_eq!(asked(&app, known("/echo"), b"1234").body(), b"1234");
}

/// A host's body nobody may ask for.
struct Unasked;

impl BodySource for Unasked {
    fn poll_piece(
        &mut self,
        _: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Option<Result<Vec<u8>, Unread>>> {
        panic!("a stranger's body is asked for")
    }
}

#[test]
fn a_stranger_s_body_that_goes_by_in_pieces_is_never_asked_for() {
    let app = app(&Counted::default());
    for path in ["/pieces", "/echo"] {
        let request = Request::post(path).body(Unasked).unwrap();
        let answer = answered(app.answer_pieces(request, StoppedTimer::default(), None)).unwrap();
        assert_eq!(answer.status(), StatusCode::UNAUTHORIZED, "{path}");
    }
}

#[test]
fn whoever_is_let_in_is_answered_as_ever_and_no_admission_runs_twice() {
    let counted = Counted::default();
    let app = app(&counted);
    let known = |path: &str| asked(&app, Request::get(path).header("x-sender", "1"), b"");
    assert_eq!(known("/mine").body(), b"mine");
    assert_eq!(counted.taken(), (1, 1));
    assert_eq!(known("/plain").body(), b"plain");
    assert_eq!(counted.taken(), (1, 0));
    assert_eq!(kind(&known("/nowhere")), "not_found");
    let posted = Request::post("/plain").header("x-sender", "1");
    assert_eq!(kind(&asked(&app, posted, b"")), "method_not_allowed");
    assert_eq!(counted.taken(), (2, 0));
}

#[test]
fn an_open_path_is_answered_as_if_nothing_were_asked_first() {
    let counted = Counted::default();
    let app = app(&counted);
    assert_eq!(asked(&app, Request::get("/open"), b"").body(), b"open");
    assert_eq!(
        kind(&asked(&app, Request::get("/open/x"), b"")),
        "not_found"
    );
    assert_eq!(
        kind(&asked(&app, Request::post("/open"), b"12345")),
        "too_large"
    );
    assert_eq!(counted.taken(), (0, 0));
    assert_eq!(
        asked(&app, Request::get("/open/x/y"), b"").status(),
        StatusCode::UNAUTHORIZED
    );
}

#[test]
fn an_open_path_is_open_as_it_is_written_and_no_other_way() {
    let counted = Counted::default();
    let app = app(&counted);
    for path in [
        "/OPEN",
        "/open/",
        "//open",
        "/%6fpen",
        "/open%2F",
        "/open/%2e%2e",
        "/open/../mine",
        "/open/x/",
        "/./open",
        "/open;x",
    ] {
        let answer = asked(&app, Request::get(path), b"");
        assert_eq!(answer.status(), StatusCode::UNAUTHORIZED, "{path}");
        assert_eq!(counted.taken(), (1, 0), "{path}");
    }
    // What follows the path is no part of it.
    assert_eq!(
        asked(&app, Request::get("/open?x=/mine"), b"").body(),
        b"open"
    );
    assert_eq!(counted.taken(), (0, 0));
}

#[cfg(feature = "limit")]
#[test]
fn a_stranger_past_a_rate_limit_costs_the_store_nothing() {
    use lunarlight_store::{Limit, Limiter, Rate};
    use lunarlight_testkit::{FakeKv, StoppedClock};

    use crate::{Fails, RateLimits};

    let limiter = Limiter::new(
        FakeKv::default(),
        StoppedClock::default(),
        vec!["limits".to_owned()],
    );
    let one = Limit::new("all", Rate::every(Duration::from_secs(60)).burst(1));
    let limits =
        RateLimits::new(limiter).limit(one, Fails::Closed, |_: &Parts| Some("all".to_owned()));
    let counted = Counted::default();
    let app = app(&counted).rate_limits(limits);
    let first = asked(&app, Request::get("/nowhere"), b"");
    assert_eq!(first.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(counted.taken(), (1, 0));
    for path in ["/nowhere", "/mine"] {
        let answer = asked(&app, Request::get(path), b"");
        assert_eq!(answer.status(), StatusCode::TOO_MANY_REQUESTS, "{path}");
    }
    assert_eq!(counted.taken(), (0, 0));
}

#[test]
fn a_store_that_breaks_is_a_fault_whatever_was_asked_for() {
    let app = app(&Counted::default());
    for path in ["/mine", "/nowhere"] {
        let answer = asked(&app, Request::get(path).header("x-broken", "1"), b"");
        assert_eq!(kind(&answer), "panicked", "{path}");
    }
}

#[test]
fn a_connection_past_the_router_is_held_to_it_too() {
    let counted = Counted::default();
    let app = app(&counted).connecting(<Sender as Extract<()>>::wiring());
    let admitted = |request: Builder| {
        let (mut head, ()) = request.body(()).unwrap().into_parts();
        let passed = answered(app.admit(&mut head)).unwrap();
        (passed.map(drop).map_err(|answer| answer.status()), head)
    };
    let (refused, _) = admitted(Request::get("/rooms/7"));
    assert_eq!(refused, Err(StatusCode::UNAUTHORIZED));
    assert_eq!(counted.taken(), (1, 0));
    let (passed, head) = admitted(Request::get("/rooms/7").header("x-sender", "1"));
    assert_eq!(passed, Ok(()));
    assert_eq!(head.uri.path(), "/rooms/7");
    assert!(head.extensions.get::<Sender>().is_some());
    assert_eq!(counted.taken(), (1, 0));
}

/// Takes what `N` says.
struct Taking<N>(std::marker::PhantomData<N>);

/// What an extractor of the tests' needs.
trait Needs: 'static {
    fn needs() -> Wiring;
}

impl<C, N: Needs> Extract<C> for Taking<N> {
    type Refused = Refusal;

    fn wiring() -> Wiring {
        N::needs()
    }

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, Refusal> {
        let kept = incoming.extensions().get::<&'static str>();
        kept.map(|_| Self(std::marker::PhantomData))
            .ok_or(Refusal::NotFound)
    }
}

/// Middleware that lets every request past.
struct Passing;

impl Before for Passing {
    fn before(&self, _: &mut Parts) -> impl Future<Output = Result<(), Answered>> + Send {
        std::future::ready(Ok(()))
    }
}

enum Middleware {}

impl Needs for Middleware {
    fn needs() -> Wiring {
        Wiring::of(Need::middleware::<Passing>("a pass", "`Passing`"))
    }
}

enum Whole {}

impl Needs for Whole {
    fn needs() -> Wiring {
        Wiring::whole_body("a form")
    }
}

enum Named {}

impl Needs for Named {
    fn needs() -> Wiring {
        Wiring::of(Need::parameter("id"))
    }
}

enum Pieces {}

impl Needs for Pieces {
    fn needs() -> Wiring {
        <BodyStream as Extract<()>>::wiring()
    }
}

enum Kept {}

impl Needs for Kept {
    fn needs() -> Wiring {
        Wiring::nothing().keeping("kept")
    }
}

/// Why an application that takes what `N` needs first does not start on a
/// host that runs everything, or nothing where it does.
fn unstarted<N: Needs>() -> Option<String> {
    let app = App::new(())
        .before(Passing)
        .admitting_first::<Taking<N>>(&[])
        .unwrap();
    match answered(app.start(Runs::everything())).unwrap() {
        Ok(_) => None,
        Err(StartError::Unwired { unwired }) => Some(unwired[0].to_string()),
        Err(other) => panic!("{other}"),
    }
}

#[test]
fn what_nothing_gives_before_a_route_is_looked_for_stops_the_start() {
    let taken = |need: &str| {
        Some(format!(
            "what is taken before a route is looked for takes {need}"
        ))
    };
    assert_eq!(
        unstarted::<Middleware>(),
        taken("a pass, which `Passing` gives")
    );
    assert_eq!(
        unstarted::<Whole>(),
        taken("a form, which is read of a body it is not handed")
    );
    assert_eq!(
        unstarted::<Named>(),
        taken("the path's `id`, which its template does not name")
    );
    assert!(unstarted::<Pieces>().is_some());
    assert_eq!(unstarted::<Kept>(), None);
}

#[test]
fn what_an_extractor_keeps_is_beside_the_request() {
    let app = App::new(())
        .admitting_first::<Taking<Kept>>(&[])
        .unwrap()
        .get("/", || async { "in" })
        .unwrap();
    assert_eq!(asked(&app, Request::get("/"), b"").body(), b"in");
}

/// What has [`Senders`] asked before a route is looked for, and lets everybody in.
struct Maybe;

impl<C> Extract<C> for Maybe {
    type Refused = StatusCode;

    fn wiring() -> Wiring {
        Wiring::of(Need::admission::<Senders>("who sent it", "`Senders`"))
    }

    fn extract(_: &Incoming, _: &Arc<C>) -> Result<Self, StatusCode> {
        Ok(Self)
    }
}

/// The words of a `405`, by who asks, and of every other refusal by its kind.
fn worded(refusal: &Refusal, asked: &Parts) -> Response {
    let whom = match asked.extensions.get::<Sender>() {
        Some(_) => "sender",
        None => "stranger",
    };
    let words = format!("{} by a {whom} at {}", refusal.kind(), asked.uri.path());
    let mut answer = Response::new(words.into_bytes());
    *answer.status_mut() = refusal.status();
    answer
}

#[test]
fn a_refusal_is_written_with_what_the_admissions_put_beside_the_request() {
    let counted = Counted::default();
    let app = App::new(())
        .admitting(Senders(Arc::clone(&counted.senders)))
        .admitting_first::<Maybe>(&[])
        .unwrap()
        .refusals(|refusal, asked, _| Some(worded(refusal, asked)))
        .get("/plain", || async { "plain" })
        .unwrap()
        .post("/echo", || async { Err::<(), _>(Refusal::Text) })
        .unwrap();
    for (request, said) in [
        (
            Request::put("/plain"),
            "method_not_allowed by a stranger at /plain",
        ),
        (
            Request::put("/plain").header("x-sender", "1"),
            "method_not_allowed by a sender at /plain",
        ),
        (
            Request::get("/nowhere").header("x-sender", "1"),
            "not_found by a sender at /nowhere",
        ),
        (
            Request::post("/echo").header("x-sender", "1"),
            "text by a sender at /echo",
        ),
    ] {
        let answer = asked(&app, request, b"");
        assert_eq!(String::from_utf8_lossy(answer.body()), said);
    }
}

#[test]
fn an_open_path_that_is_no_template_is_refused() {
    let refused = App::new(()).admitting_first::<Sender>(&["/open", "sign-in"]);
    let Err(RouteError::Template { written, .. }) = refused else {
        panic!("`sign-in` starts with no `/`");
    };
    assert_eq!(written, "sign-in");
}

#[test]
fn a_route_is_admitted_first_unless_each_of_its_paths_is_open() {
    let open = ["/open", "/pages/{page}", "/a/{x}b{y}"];
    let app = App::new(()).admitting_first::<Sender>(&open).unwrap();
    assert!(app.is_admitting_first());
    for (template, held) in [
        ("/open", false),
        ("/pages/{name}", false),
        ("/pages/first", false),
        ("/pages/{name}.txt", false),
        ("/a/{one}b{two}", false),
        ("/a/{one}bb", false),
        ("/{any}", true),
        ("/pages/{name}/notes", true),
        ("/a/{abc}", true),
        ("/a/{one}-{two}", true),
        ("/mine", true),
    ] {
        let template = PathTemplate::new(template).unwrap();
        assert_eq!(app.admits_first(&template), held, "{}", template.as_str());
        assert!(!App::new(()).admits_first(&template));
    }
    assert!(!App::new(()).is_admitting_first());
}

#[test]
fn a_route_of_the_rest_of_a_path_is_open_where_every_depth_of_it_is() {
    let rest = PathTemplate::new("/files/{owner}/{+path}").unwrap();
    for (open, held) in [
        (&["/files/{+any}"][..], false),
        (&["/files/{owner}/{+any}"], false),
        (&["/{+any}"], false),
        (&[], true),
        (&["/files/{owner}/{name}"], true),
        (&["/files/{owner}/{dir}/{+any}"], true),
        (
            &["/files/{owner}/{name}", "/files/{owner}/{dir}/{name}"],
            true,
        ),
        // `/files/ada/a/` is neither's.
        (
            &["/files/{owner}/{name}", "/files/{owner}/{dir}/{+any}"],
            true,
        ),
    ] {
        let app = App::new(()).admitting_first::<Sender>(open).unwrap();
        assert_eq!(app.admits_first(&rest), held, "{open:?}");
    }
}

/// An admission that has each request ask for another path.
struct Elsewhere;

impl Admission for Elsewhere {
    fn admit(&self, request: &mut Parts) -> impl Future<Output = ()> + Send {
        request.uri = http::Uri::from_static("/b/2");
        std::future::ready(())
    }
}

impl<C> Extract<C> for Elsewhere {
    type Refused = StatusCode;

    fn wiring() -> Wiring {
        Wiring::of(Need::admission::<Self>("another path", "`Elsewhere`"))
    }

    fn extract(_: &Incoming, _: &Arc<C>) -> Result<Self, StatusCode> {
        Ok(Self)
    }
}

#[test]
fn a_route_is_found_once_whatever_an_admission_makes_of_the_path() {
    let named = |route: &'static str| {
        move |path: crate::Path| async move { format!("{route} {}", path.get("id").unwrap_or("")) }
    };
    let app = App::new(())
        .admitting(Elsewhere)
        .admitting_first::<Elsewhere>(&[])
        .unwrap()
        .get("/a/{id}", named("a"))
        .unwrap()
        .get("/b/{id}", named("b"))
        .unwrap();
    let answer = asked(&app, Request::get("/a/1"), b"");
    assert_eq!(answer.body(), b"a 1");
}
