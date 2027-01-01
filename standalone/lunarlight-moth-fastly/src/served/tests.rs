use std::convert::Infallible;
use std::future;
use std::io::{self, Read};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use http::Method;
use http::header::{CONTENT_LENGTH, CONTENT_TYPE};
use lunarlight_moth::{
    After, AnswerStream, Body, Feature, Later, Leave, Limits, Refusal, RouteError, conformance,
};
use lunarlight_port::Boxed;
use lunarlight_rand::SystemRandom;

use super::*;
use crate::testing::{Broken, received, yielded};

/// The body of a request that has none.
const NONE: &[u8] = b"";

/// The body it was handed.
async fn echo(body: Body) -> Vec<u8> {
    body.into_vec()
}

/// An answer that waits for what never comes.
async fn waits() -> &'static str {
    future::pending().await
}

/// The tests' application, which reads at most four bytes of a body, and
/// says at `/started` whether it had started when it was asked. Every one here
/// holds nothing, so a request is served through one instantiation of the
/// host's code, which is measured whole.
fn app() -> Result<App<()>, RouteError> {
    let started = Arc::new(AtomicBool::new(false));
    let marked = Arc::clone(&started);
    let mark = async move {
        marked.store(true, Ordering::SeqCst);
        Ok::<(), Infallible>(())
    };
    App::new(())
        .limits(Limits::new().body(4))
        .starting("mark", mark)
        .get("/started", move || {
            future::ready(started.load(Ordering::SeqCst).to_string())
        })?
        .post("/echo", echo)?
        .get("/waits", waits)
}

/// What the application `built` answers `method` to `path` with, with
/// `headers` and `body`.
fn answered<C: Send + Sync + 'static>(
    built: Result<App<C>, RouteError>,
    method: &Method,
    path: &str,
    headers: &[(HeaderName, HeaderValue)],
    body: impl Read + Send + 'static,
) -> Result<Response, Unanswered> {
    let url = format!("https://notes.example{path}");
    respond(built, SystemRandom, received(method, &url, headers, body))
        .map(|answered| answered.response)
}

/// What the tests' application answers `method` to `path` with, with no
/// header and `body`.
fn answer(method: &Method, path: &str, body: impl Read + Send + 'static) -> Response {
    answered(app(), method, path, &[], body).unwrap()
}

/// Why the application `built` did not answer `method` to `path`, sent with
/// a body that breaks off where it is read.
fn unserved<C>(built: Result<App<C>, RouteError>, method: &Method, path: &str) -> Unserved
where
    C: Send + Sync + 'static,
{
    answered(built, method, path, &[], Broken)
        .unwrap_err()
        .unserved
}

#[test]
fn a_request_is_answered_once_the_application_has_started() {
    let response = answer(&Method::GET, "/started", NONE);
    assert_eq!(response.status(), 200);
    assert_eq!(response.body(), b"true");
}

#[test]
fn each_request_s_id_is_drawn_from_the_host_s_random_bytes() {
    let response = answer(&Method::GET, "/started", NONE);
    let id = response.headers()["x-request-id"].to_str().unwrap();
    assert_eq!(id.len(), 32, "{id}");
    let lower = |byte: u8| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte);
    assert!(id.bytes().all(lower), "{id}");
    let again = answer(&Method::GET, "/started", NONE);
    assert_ne!(again.headers()["x-request-id"], id);
}

#[test]
fn what_the_application_logs_is_timed_by_the_service_s_clock() {
    let timed = Arc::new(AtomicBool::new(false));
    let marked = Arc::clone(&timed);
    let built = app().map(|app| {
        app.log(move |line: &Line| marked.store(line.time().is_some(), Ordering::SeqCst))
    });
    answered(built, &Method::GET, "/started", &[], NONE).unwrap();
    assert!(timed.load(Ordering::SeqCst));
}

#[test]
fn a_request_is_routed_by_the_path_of_its_url() {
    let response = answer(&Method::GET, "/nowhere", NONE);
    assert_eq!(response.status(), 404);
    assert_eq!(response.headers()[CONTENT_TYPE], "application/problem+json");
    assert_eq!(answer(&Method::DELETE, "/started", NONE).status(), 405);
    let response = answer(&Method::HEAD, "/started", NONE);
    assert_eq!(response.status(), 200);
    assert_eq!(response.body(), b"");
}

#[test]
fn a_body_is_handed_over_as_far_as_the_application_reads_one() {
    let response = answer(&Method::POST, "/echo", &b"abcd"[..]);
    assert_eq!(response.status(), 200);
    assert_eq!(response.body(), b"abcd");
    // One byte past the limit is read, and the application refuses it.
    assert_eq!(
        answer(&Method::POST, "/echo", &b"abcdefgh"[..]).status(),
        413
    );
    // None of a body announced as longer is read.
    let announced = [(CONTENT_LENGTH, HeaderValue::from_static("9"))];
    let response = answered(app(), &Method::POST, "/echo", &announced, Broken);
    assert_eq!(response.unwrap().status(), 413);
}

/// On Compute itself a panic ends the run once its line is written, so only
/// where one unwinds is it answered.
#[cfg(panic = "unwind")]
#[test]
fn a_handler_that_panics_is_answered_and_its_line_written() {
    let panicking = || -> future::Ready<&'static str> { panic!("no row of that id") };
    let built = App::new(()).get("/panicking", panicking);
    let answered = answered(built, &Method::GET, "/panicking", &[], NONE);
    assert_eq!(answered.unwrap().status(), 500);
}

#[test]
fn an_application_that_was_not_built_answers_nothing() {
    let built = Err::<App<()>, _>("the store could not be opened");
    let received = received(&Method::GET, "https://notes.example/started", &[], Broken);
    let unanswered = respond(built, SystemRandom, received).unwrap_err();
    assert!(
        matches!(unanswered.unserved, Unserved::Unbuilt),
        "{unanswered:?}"
    );
    assert_eq!(unanswered.line.level(), Level::Error);
    assert_eq!(
        unanswered.line.text(),
        "lunarlight-moth-fastly: the application could not be built"
    );
}

#[test]
fn the_line_of_a_request_unanswered_says_why_as_this_host_s_own() {
    let unanswered = answered(app(), &Method::GET, "/a b", &[], NONE).unwrap_err();
    assert!(
        matches!(unanswered.unserved, Unserved::Target),
        "{unanswered:?}"
    );
    assert_eq!(unanswered.line.level(), Level::Error);
    assert_eq!(
        unanswered.line.text(),
        "lunarlight-moth-fastly: the request's URL is no URI the http crate reads"
    );
    let failing = future::ready(Err::<(), _>(io::Error::other(
        "postgres://admin:hunter2@db",
    )));
    let built = app().map(|app| app.starting("migrate", failing));
    let unanswered = answered(built, &Method::GET, "/started", &[], NONE).unwrap_err();
    assert_eq!(
        unanswered.line.text(),
        "lunarlight-moth-fastly: the application did not start: the start step `migrate` failed"
    );
}

#[test]
fn an_application_whose_start_failed_answers_nothing_and_its_request_is_not_read() {
    let failing = future::ready(Err::<(), _>(io::Error::other(
        "postgres://admin:hunter2@db",
    )));
    let built = app().map(|app| app.starting("migrate", failing));
    let unserved = unserved(built, &Method::POST, "/echo");
    assert!(
        matches!(&unserved, Unserved::Unstarted(failed) if failed.step() == Some("migrate")),
        "{unserved}"
    );
}

/// Consumers of queues, which no Compute service hands a message.
struct Consumers;

impl Feature for Consumers {
    fn work(&self) -> Option<&'static str> {
        Some("the consumers of its queues")
    }
}

#[test]
fn an_application_that_keeps_work_of_its_own_is_not_started() {
    let built = app().map(|app| app.keep(Consumers));
    let unserved = unserved(built, &Method::GET, "/started");
    assert!(
        matches!(&unserved, Unserved::Unstarted(failed) if failed.kind() == "unrun"),
        "{unserved}"
    );
}

#[test]
fn an_application_whose_start_waits_answers_nothing_and_its_request_is_not_read() {
    let waiting = future::pending::<Result<(), Infallible>>();
    let built = app().map(|app| app.starting("wait", waiting));
    let unserved = unserved(built, &Method::POST, "/echo");
    assert!(matches!(unserved, Unserved::StartWaiting), "{unserved}");
}

#[test]
fn a_request_that_is_none_is_answered_in_the_application_s_place() {
    let unserved = unserved(app(), &Method::GET, "/a b");
    assert!(matches!(unserved, Unserved::Target), "{unserved}");
}

#[test]
fn a_body_that_breaks_off_is_refused_by_the_application_with_a_line_of_the_host_s() {
    let done = Arc::new(AtomicBool::new(false));
    let built = app().map(|app| app.after(Done(Arc::clone(&done))));
    let url = "https://notes.example/echo";
    let sent = received(&Method::POST, url, &[], Broken);
    let answered = respond(built, SystemRandom, sent).unwrap();
    assert_eq!(answered.response.status(), 400);
    let headers = answered.response.headers();
    assert_eq!(headers[CONTENT_TYPE], "application/problem+json");
    assert!(headers.contains_key("x-request-id"));
    let line = answered.line.as_ref().unwrap();
    assert_eq!(line.level(), Level::Error);
    assert_eq!(
        line.text(),
        "lunarlight-moth-fastly: the request's body broke off before it was read"
    );
    assert_eq!(answered.worked().map(|line| line.to_string()), None);
    assert!(done.load(Ordering::SeqCst));
}

/// A body whose time runs out when it is read, as Compute says of one whose
/// client sends nothing more.
struct TimedOut;

impl Read for TimedOut {
    fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
        Err(io::Error::from(io::ErrorKind::TimedOut))
    }
}

#[test]
fn a_body_whose_time_ran_out_is_refused_as_late_with_a_line_of_the_host_s() {
    let url = "https://notes.example/echo";
    let sent = received(&Method::POST, url, &[], TimedOut);
    let answered = respond(app(), SystemRandom, sent).unwrap();
    assert_eq!(answered.response.status(), 408);
    let line = answered.line.as_ref().unwrap();
    assert_eq!(line.level(), Level::Error);
    assert_eq!(
        line.text(),
        "lunarlight-moth-fastly: the request's body did not arrive in time"
    );
}

#[test]
fn an_answer_that_waits_is_answered_in_the_application_s_place() {
    let waited = answered(app(), &Method::GET, "/waits", &[], NONE).unwrap_err();
    assert!(
        matches!(waited.unserved, Unserved::AnswerWaiting),
        "{waited:?}"
    );
    assert_eq!(waited.line.level(), Level::Error);
}

/// What notes that its work was done, all that is held where the host
/// stops once it is.
struct Done(Arc<AtomicBool>);

impl After for Done {
    fn after(&self, then: Then) -> Option<Boxed<'static, ()>> {
        let done = Arc::clone(&self.0);
        let stops = then == Then::Stops;
        Some(Box::pin(async move { done.store(stops, Ordering::SeqCst) }))
    }
}

#[test]
fn an_answer_comes_with_the_work_the_application_does_once_it_has_answered() {
    let done = Arc::new(AtomicBool::new(false));
    let built = app().map(|app| app.after(Done(Arc::clone(&done))));
    let url = "https://notes.example/started";
    let answered = respond(built, SystemRandom, received(&Method::GET, url, &[], NONE)).unwrap();
    assert_eq!(answered.response.status(), 200);
    assert_eq!(answered.worked().map(|line| line.to_string()), None);
    assert!(done.load(Ordering::SeqCst));
    let alone = respond(app(), SystemRandom, received(&Method::GET, url, &[], NONE)).unwrap();
    assert!(alone.worked().is_none());
    assert!(alone.line.is_none());
}

/// Work after an answer that yields and then, where it `waits`, waits for what
/// never comes.
struct Slow {
    waits: bool,
    done: Arc<AtomicBool>,
}

impl After for Slow {
    fn after(&self, _: Then) -> Option<Boxed<'static, ()>> {
        let (waits, done) = (self.waits, Arc::clone(&self.done));
        Some(Box::pin(async move {
            yielded().await;
            if waits {
                future::pending::<()>().await;
            }
            done.store(true, Ordering::SeqCst);
        }))
    }
}

#[test]
fn a_start_an_answer_and_the_work_after_it_go_on_where_they_yield() {
    let done = Arc::new(AtomicBool::new(false));
    let slow = Slow {
        waits: false,
        done: Arc::clone(&done),
    };
    let start = async {
        yielded().await;
        Ok::<(), Infallible>(())
    };
    let yields = || async {
        yielded().await;
        yielded().await;
        "yielded"
    };
    let built = App::new(()).starting("yields", start).after(slow);
    let built = built.get("/yields", yields);
    let url = "https://notes.example/yields";
    let answered = respond(built, SystemRandom, received(&Method::GET, url, &[], NONE)).unwrap();
    assert_eq!(answered.response.body(), b"yielded");
    assert!(answered.worked().is_none());
    assert!(done.load(Ordering::SeqCst));
}

#[test]
fn work_after_an_answer_that_waits_is_cut_and_said() {
    let done = Arc::new(AtomicBool::new(false));
    let slow = Slow {
        waits: true,
        done: Arc::clone(&done),
    };
    let built = app().map(|app| app.after(slow));
    let url = "https://notes.example/started";
    let answered = respond(built, SystemRandom, received(&Method::GET, url, &[], NONE)).unwrap();
    assert_eq!(
        answered.worked().unwrap().to_string(),
        "error lunarlight-moth-fastly: the work after an answer was cut: it waited for something that nothing here wakes"
    );
    assert!(!done.load(Ordering::SeqCst));
}

/// Leaves work that waits for what never comes.
async fn stuck(leave: Leave) -> Result<&'static str, Refusal> {
    leave
        .place()?
        .leave("stuck", future::pending::<()>(), |_| async {});
    Ok("left")
}

#[test]
fn the_work_a_handler_left_that_the_run_s_end_leaves_undone_is_named_once() {
    let built = app().map(|app| app.later(Later::new(std::num::NonZeroUsize::MIN)));
    let built = built.and_then(|app| app.post("/stuck", stuck));
    let url = "https://notes.example/stuck";
    let answered = respond(built, SystemRandom, received(&Method::POST, url, &[], NONE)).unwrap();
    assert_eq!(answered.response.body(), b"left");
    assert!(answered.worked().is_some(), "the work waits, and is cut");
    let lines: Vec<String> = answered
        .unfinished()
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(
        lines,
        ["warning lunarlight-moth-fastly: the work `stuck` a handler left was not done"]
    );
    assert!(answered.unfinished().is_empty(), "each is named once");
}

/// Leaves work that waits for what never comes, and whose telling that it
/// was not done waits too.
async fn stuck_twice(leave: Leave) -> Result<&'static str, Refusal> {
    leave
        .place()?
        .leave("stuck", future::pending::<()>(), |_| future::pending());
    Ok("left")
}

#[test]
fn telling_the_work_left_undone_that_waits_is_cut_and_said() {
    let built = app().map(|app| app.later(Later::new(std::num::NonZeroUsize::MIN)));
    let built = built.and_then(|app| app.post("/stuck", stuck_twice));
    let url = "https://notes.example/stuck";
    let answered = respond(built, SystemRandom, received(&Method::POST, url, &[], NONE)).unwrap();
    assert!(answered.worked().is_some(), "the work waits, and is cut");
    let lines: Vec<String> = answered
        .unfinished()
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(
        lines,
        [
            "warning lunarlight-moth-fastly: the work `stuck` a handler left was not done",
            "error lunarlight-moth-fastly: telling the work handlers left that it was not done was cut: it waited for something that nothing here wakes",
        ]
    );
}

#[test]
fn an_answer_shows_its_response_and_whether_more_of_it_is_written() {
    let url = "https://notes.example/started";
    let answered = respond(app(), SystemRandom, received(&Method::GET, url, &[], NONE)).unwrap();
    let response = format!("{:?}", answered.response);
    assert_eq!(
        format!("{answered:?}"),
        format!("Answered {{ response: {response}, pieces: None, queue: false, line: None, .. }}")
    );
}

/// How many bytes `body` has, as the route every host is held to reads it
/// piece by piece and answers it.
fn measuring(body: impl Read + Send + 'static) -> Answered<()> {
    let built = conformance::streaming(App::new(()));
    let url = "https://notes.example/measured";
    let sent = received(&Method::POST, url, &[], body);
    respond(built, SystemRandom, sent).unwrap()
}

#[test]
fn a_body_its_handler_takes_piece_by_piece_is_read_as_it_asks() {
    let answered = measuring(io::repeat(7).take(20_000));
    assert_eq!(answered.response.body(), b"20000 bytes");
    let broken = measuring(Broken);
    assert_eq!(broken.response.status(), 400);
    // Its handler was told, so the host has nothing to say.
    assert!(broken.line.is_none());
}

#[test]
fn an_answer_its_handler_writes_piece_by_piece_is_handed_over_to_be_written() {
    async fn numbers(answer: AnswerStream) -> Pieces {
        answer.produced(1, |mut writer| async move {
            for number in ["one", "two", "three"] {
                writer.send(number).await?;
            }
            writer.end()
        })
    }
    let built = App::new(()).get("/numbers", numbers);
    let url = "https://notes.example/numbers";
    let sent = received(&Method::GET, url, &[], NONE);
    let mut answered = respond(built, SystemRandom, sent).unwrap();
    assert_eq!(answered.response.body(), b"");
    let mut client = Vec::new();
    assert!(body::wrote(answered.pieces.take().unwrap(), &mut client));
    assert_eq!(client, b"onetwothree");
}

#[test]
fn a_job_an_answer_wakes_is_not_run_and_the_application_says_so() {
    let lines = Arc::new(std::sync::Mutex::new(Vec::new()));
    let written = Arc::clone(&lines);
    let app = app().and_then(|app| {
        app.get("/wake", || async {
            let mut answer = Response::new(b"woken".to_vec());
            Wake::at("tidy", std::time::UNIX_EPOCH).on(&mut answer);
            answer
        })
    });
    let app = app.map(|app| {
        app.log(move |line: &Line| written.lock().unwrap().push(line.text().to_owned()))
    });
    let response = answered(app, &Method::GET, "/wake", &[], NONE).unwrap();
    assert_eq!(response.body(), b"woken");
    assert!(response.extensions().get::<Wake>().is_none());
    let unwoken = "the job `tidy` was to be woken, and is not: its host waits for no instant";
    let lines = lines.lock().unwrap();
    assert!(lines.iter().any(|line| line == unwoken), "{lines:?}");
}
