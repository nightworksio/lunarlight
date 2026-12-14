use std::convert::Infallible;
use std::future;
use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use http::header::{CONTENT_LENGTH, CONTENT_TYPE};
use http::{Method, Version};
use lunarlight_moth::{Body, Limits, RouteError};
use lunarlight_rand::SystemRandom;

use super::*;

/// A body that breaks off whenever it is read, which a request whose body
/// must not be read is sent with.
struct Broken;

impl Read for Broken {
    fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
        Err(io::Error::new(io::ErrorKind::ConnectionReset, "the client went away"))
    }
}

/// The body of a request that has none.
const NONE: &[u8] = b"";

/// What the tests' application holds: whether its start has run.
struct Context {
    started: Arc<AtomicBool>,
}

/// Whether the application had started when it was asked.
async fn has_started(context: Arc<Context>) -> String {
    context.started.load(Ordering::SeqCst).to_string()
}

/// The body it was handed.
async fn echo(Body(body): Body) -> Vec<u8> {
    body
}

/// An answer that waits for what never comes.
async fn waits() -> &'static str {
    future::pending::<()>().await;
    "never"
}

/// The tests' application, which reads at most four bytes of a body, and
/// marks its context started as it starts.
fn app() -> Result<App<Context>, RouteError> {
    let started = Arc::new(AtomicBool::new(false));
    let marked = Arc::clone(&started);
    let mark = async move {
        marked.store(true, Ordering::SeqCst);
        Ok::<(), Infallible>(())
    };
    App::new(Context { started })
        .limits(Limits::new().body(4))
        .starting("mark", mark)
        .get("/started", has_started)?
        .post("/echo", echo)?
        .get("/waits", waits)
}

/// A request of `method` to `url`, with `headers` and `body`.
fn received<'h, R: Read>(
    method: &'h Method,
    url: &'h str,
    headers: &'h [(HeaderName, HeaderValue)],
    body: R,
) -> Received<'h, impl Iterator<Item = (&'h HeaderName, &'h HeaderValue)>, R> {
    Received {
        method,
        url,
        version: Version::HTTP_11,
        headers: headers.iter().map(|(name, value)| (name, value)),
        body,
    }
}

/// What the application `built` answers `method` to `path` with, with
/// `headers` and `body`.
fn answered<C: Send + Sync + 'static>(
    built: Result<App<C>, RouteError>,
    method: &Method,
    path: &str,
    headers: &[(HeaderName, HeaderValue)],
    body: impl Read,
) -> Result<Response, Unserved> {
    let url = format!("https://notes.example{path}");
    respond(built, SystemRandom, received(method, &url, headers, body))
}

/// What the tests' application answers `method` to `path` with, with no
/// header and `body`.
fn answer(method: &Method, path: &str, body: impl Read) -> Response {
    answered(app(), method, path, &[], body).unwrap()
}

/// Why the tests' application `built` did not answer `method` to `path`
/// with `body`.
fn unserved<C>(built: Result<App<C>, RouteError>, method: &Method, path: &str) -> Unserved
where
    C: Send + Sync + 'static,
{
    answered(built, method, path, &[], Broken).unwrap_err()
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
fn a_request_is_routed_by_the_path_of_its_url() {
    let response = answer(&Method::GET, "/nowhere", NONE);
    assert_eq!(response.status(), 404);
    assert_eq!(response.headers()[CONTENT_TYPE], "application/problem+json");
    assert_eq!(answer(&Method::DELETE, "/started", NONE).status(), 405);
    let response = answer(&Method::HEAD, "/started", NONE);
    assert_eq!(response.status(), 200);
    assert!(response.body().is_empty());
}

#[test]
fn a_body_is_handed_over_as_far_as_the_application_reads_one() {
    let response = answer(&Method::POST, "/echo", &b"abcd"[..]);
    assert_eq!(response.status(), 200);
    assert_eq!(response.body(), b"abcd");
    // One byte past the limit is read, and the application refuses it.
    assert_eq!(answer(&Method::POST, "/echo", &b"abcdefgh"[..]).status(), 413);
    // None of a body announced as longer is read.
    let announced = [(CONTENT_LENGTH, HeaderValue::from_static("9"))];
    let response = answered(app(), &Method::POST, "/echo", &announced, Broken);
    assert_eq!(response.unwrap().status(), 413);
}

#[test]
fn an_application_that_was_not_built_answers_nothing() {
    let built = Err::<App<Context>, _>("the store could not be opened");
    let received = received(&Method::GET, "https://notes.example/started", &[], Broken);
    let unserved = respond(built, SystemRandom, received).unwrap_err();
    assert!(matches!(unserved, Unserved::Unbuilt), "{unserved}");
}

#[test]
fn an_application_whose_start_failed_answers_nothing_and_its_request_is_not_read() {
    let failing = future::ready(Err::<(), _>(io::Error::other("postgres://admin:hunter2@db")));
    let built = app().map(|app| app.starting("migrate", failing));
    let Unserved::Unstarted(failed) = unserved(built, &Method::POST, "/echo") else {
        panic!("a start that failed is answered as one");
    };
    assert_eq!(failed.step(), "migrate");
}

#[test]
fn an_application_whose_start_waits_answers_nothing_and_its_request_is_not_read() {
    let waiting = future::pending::<Result<(), Infallible>>();
    let built = app().map(|app| app.starting("wait", waiting));
    let unserved = unserved(built, &Method::POST, "/echo");
    assert!(matches!(unserved, Unserved::StartWaiting), "{unserved}");
}

#[test]
fn a_request_that_cannot_be_read_is_answered_in_the_application_s_place() {
    let unserved_target = unserved(app(), &Method::GET, "/a b");
    assert!(matches!(unserved_target, Unserved::Target), "{unserved_target}");
    let unserved_body = unserved(app(), &Method::POST, "/echo");
    assert!(matches!(unserved_body, Unserved::Body), "{unserved_body}");
}

#[test]
fn an_answer_that_waits_is_answered_in_the_application_s_place() {
    let waited = answered(app(), &Method::GET, "/waits", &[], NONE).unwrap_err();
    assert!(matches!(waited, Unserved::AnswerWaiting), "{waited}");
}
