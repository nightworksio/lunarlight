use std::sync::{Arc, Mutex};

use http::request::Parts;
use http::{Method, Request, StatusCode};
use lunarlight_testkit::answered as polled;

use super::*;
use crate::admission::Admission;
use crate::answer::{Answered, Response};
use crate::ids::RequestId;
use crate::log::kept;
use crate::testing::{Following, answered, kind, reading};
use crate::watch::{Watch, Watching};
use crate::{Group, before_fn};
use lunarlight_log::Level;

/// What the tests' panics say: a password of a user's among it.
const SAID: &str = "no row for password=hunter2\nerror r-2 forged";

/// A `GET` of `path`, of the id `r-1`.
fn get(path: &str) -> Request<Vec<u8>> {
    let request = Request::get(path).header("x-request-id", "r-1");
    request.body(Vec::new()).unwrap()
}

/// `app`, and the lines it writes.
fn logged(app: App<()>) -> (App<()>, Arc<Mutex<Vec<Line>>>) {
    let (lines, sink) = kept();
    (app.log(move |line: &Line| sink.write(line)), lines)
}

/// That `answer` is the `500` of a panic, and `lines` say it once, under
/// the request's id, and neither shows the password.
fn broke(answer: &Response, lines: &Mutex<Vec<Line>>) {
    assert_eq!(answer.status(), StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(kind(answer), "panicked");
    assert_eq!(answer.headers()["x-request-id"], "r-1");
    assert_eq!(answer.headers()["x-frame-options"], "DENY");
    let body = String::from_utf8(answer.body().clone()).unwrap();
    assert!(!body.contains("row"), "{body}");
    let lines = lines.lock().unwrap();
    let said: Vec<&Line> = lines
        .iter()
        .filter(|line| line.text().starts_with("the application panicked: "))
        .collect();
    assert_eq!(said.len(), 1, "{lines:?}");
    let line = said[0];
    assert_eq!(line.level(), Level::Error);
    assert_eq!(line.id(), Some("r-1"));
    assert!(line.text().contains("no row for "), "{line}");
    assert!(!line.text().contains("hunter2"), "{line}");
    assert!(!line.to_string().contains('\n'), "{line}");
}

/// An admission that panics.
struct Broken;

impl Admission for Broken {
    fn admit(&self, _: &mut Parts) -> impl Future<Output = ()> + Send {
        poll_fn(|_| panic!("{SAID}"))
    }
}

/// A route that answers.
async fn fine() -> &'static str {
    "fine"
}

/// A middleware that panics.
fn breaking(_: &mut Parts) -> Result<(), Answered> {
    panic!("{SAID}")
}

/// A route that panics once it was polled.
async fn panicking() -> &'static str {
    std::future::ready(()).await;
    panic!("{SAID}")
}

#[test]
fn a_panic_of_whatever_answers_a_request_breaks_that_request_alone() {
    let at_once = || -> std::future::Ready<&'static str> { panic!("{SAID}") };
    let app = App::new(())
        .get("/fine", fine)
        .unwrap()
        .get("/awaited", panicking)
        .unwrap()
        .get("/at-once", at_once)
        .unwrap()
        .group(Group::new("/guard").guard(|_| panic!("{SAID}")), |app| {
            app.get("", fine)
        })
        .unwrap();
    let (app, lines) = logged(app);
    for path in ["/awaited", "/at-once", "/guard"] {
        lines.lock().unwrap().clear();
        broke(&answered(&app, get(path)), &lines);
        assert_eq!(answered(&app, get("/fine")).body(), b"fine");
    }
}

#[test]
fn a_panic_before_the_handler_breaks_a_request_and_a_connection_past_the_router_alike() {
    for app in [
        App::new(()).admitting(Broken),
        App::new(()).before(before_fn(breaking)),
    ] {
        // What reads what `Broken` finds, by a route and by a connection.
        let app = app.connecting(reading::<Broken>());
        let routed = app.mounted(Method::GET, "/", reading::<Broken>(), fine);
        let (app, lines) = logged(routed.unwrap());
        broke(&answered(&app, get("/")), &lines);
        lines.lock().unwrap().clear();
        let (mut head, _) = get("/").into_parts();
        let refused = polled(app.admit(&mut head)).unwrap().unwrap_err();
        broke(&refused, &lines);
    }
}

#[cfg(feature = "limit")]
#[test]
fn a_limit_that_panics_refuses_the_request_it_could_not_count() {
    use std::time::Duration;

    use lunarlight_store::{Limit, Limiter, Rate};
    use lunarlight_testkit::{FakeKv, StoppedClock};

    use crate::{Fails, RateLimits};

    let limiter = Limiter::new(FakeKv::default(), StoppedClock::default(), vec![]);
    let limit = Limit::new("each", Rate::every(Duration::from_secs(1)));
    let subject = |_: &Parts| -> Option<String> { panic!("{SAID}") };
    let limits = RateLimits::new(limiter).limit(limit, Fails::Open, subject);
    let app = App::new(()).rate_limits(limits).get("/", fine).unwrap();
    let (app, lines) = logged(app);
    broke(&answered(&app, get("/")), &lines);
    lines.lock().unwrap().clear();
    let (mut head, _) = get("/").into_parts();
    let refused = polled(app.admit(&mut head)).unwrap().unwrap_err();
    broke(&refused, &lines);
}

#[test]
fn an_application_s_own_page_that_panics_leaves_the_refusal_answered() {
    let (app, lines) = logged(App::new(()).refusals(|_, _, _| panic!("{SAID}")));
    let answer = answered(&app, get("/nowhere"));
    assert_eq!(answer.status(), StatusCode::NOT_FOUND);
    assert_eq!(kind(&answer), "not_found");
    let texts: Vec<String> = lines
        .lock()
        .unwrap()
        .iter()
        .map(|line| line.text().to_owned())
        .collect();
    let panicked = texts
        .iter()
        .filter(|text| text.starts_with("the application panicked: "));
    assert_eq!(panicked.count(), 1, "{texts:?}");
    assert!(texts.iter().any(|text| text.contains("not_found")));
}

/// A watch that keeps how each request ended, and panics as one begins
/// where it is broken.
struct Kept {
    ended: Arc<Mutex<Vec<String>>>,
    broken: bool,
}

impl Watch for Kept {
    fn request(&self, _: &mut Parts, _: Option<&RequestId>) -> Option<Box<dyn Watching>> {
        assert!(!self.broken, "{SAID}");
        Some(Box::new(Following(Arc::clone(&self.ended))))
    }
}

#[test]
fn a_watch_is_told_the_route_that_panicked_and_one_that_panics_answers_a_bare_500() {
    let ended = Arc::new(Mutex::new(Vec::new()));
    let watched = |broken| {
        let watch = Kept {
            ended: Arc::clone(&ended),
            broken,
        };
        App::new(()).watch(watch).get("/{id}", panicking).unwrap()
    };
    assert_eq!(answered(&watched(false), get("/7")).status(), 500);
    assert_eq!(
        *ended.lock().unwrap(),
        [r#"Answered { status: 500, route: Some("/{id}") }"#]
    );
    let answer = answered(&watched(true), get("/7"));
    assert_eq!(answer.status(), 500);
    assert_eq!(answer.body(), b"");
}

#[test]
fn an_application_names_a_page_for_a_panic_by_what_it_was_refused_as() {
    let page = |refusal: &Refusal, _: &Parts, _: Option<&dyn crate::Reader>| match refusal {
        Refusal::Feature { refused } if refused.refused() == Some(&Panicked) => {
            Some(Response::new(refused.kind().as_bytes().to_vec()))
        }
        _ => None,
    };
    let app = App::new(()).refusals(page).get("/", panicking).unwrap();
    assert_eq!(answered(&app, get("/")).body(), b"panicked");
    assert_eq!(
        Panicked.to_string(),
        "the application panicked as it answered"
    );
}

/// The line an application whose redactor knows `secret` writes of a handler that
/// panics with `said`.
fn written(secret: &str, said: &str) -> Line {
    let known = vec![lunarlight_secret::Secret::new(secret.to_owned())];
    let rules = lunarlight_redact::Redactor::builder().known(known);
    let said = said.to_owned();
    let panics =
        move || -> std::future::Ready<&'static str> { std::panic::panic_any(said.clone()) };
    let app = App::new(()).redactor(rules.build().unwrap());
    let (app, lines) = logged(app.get("/", panics).unwrap());
    answered(&app, get("/"));
    let lines = lines.lock().unwrap();
    let mut said = lines
        .iter()
        .filter(|line| line.text().contains("panicked: "));
    said.next().unwrap().clone()
}

#[test]
fn what_a_panic_says_is_one_line_of_a_bounded_length() {
    let line = |work: fn()| caught_at_once(work).unwrap_err().line();
    assert_eq!(
        line(|| panic!("at {}", 7)),
        "the application panicked: at 7"
    );
    assert_eq!(
        line(|| std::panic::panic_any(7)),
        "the application panicked: it said nothing"
    );
    assert_eq!(caught_at_once(|| 7).ok(), Some(7));
    let forged = written("ada-lovelace", "a\u{7}b\r\nerror r-2 forged").to_string();
    assert!(!forged.contains(['\u{7}', '\r', '\n']), "{forged}");
    let long = written("ada-lovelace", &"a ".repeat(lunarlight_log::MOST_LOG_TEXT));
    assert_eq!(long.text().len(), lunarlight_log::MOST_LOG_TEXT);
}

#[test]
fn a_secret_a_panic_says_is_withheld_wherever_it_stands_and_over_several_lines() {
    let secret = "staple horse\nbattery ada lovelace";
    for before in [0, 490, lunarlight_log::MOST_LOG_TEXT.saturating_sub(40)] {
        let line = written(secret, &format!("{} {secret}", "-".repeat(before)));
        for part in ["staple", "battery", "lovelace"] {
            assert!(!line.text().contains(part), "{before}: {line}");
        }
    }
}

#[test]
fn a_panic_shows_nothing_of_what_it_said() {
    let panic = caught_at_once(|| panic!("ada-lovelace")).unwrap_err();
    assert_eq!(format!("{panic:?}"), "Panic { .. }");
}

#[test]
fn work_that_waits_is_polled_again() {
    let mut first = true;
    let waiting = poll_fn(move |_| {
        if std::mem::replace(&mut first, false) {
            Poll::Pending
        } else {
            Poll::Ready(Method::GET)
        }
    });
    let mut work = Box::pin(caught(waiting));
    assert!(lunarlight_port::poll_once(work.as_mut()).is_pending());
    let Poll::Ready(done) = lunarlight_port::poll_once(work) else {
        panic!("the work is done the second time");
    };
    assert_eq!(done.ok(), Some(Method::GET));
}
