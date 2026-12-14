use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::Poll;

use http::StatusCode;
use http::header::ALLOW;
use lunarlight_port::poll_once;

use super::*;
use crate::extract::{Body, Holds, Part, Path, Query, Text};

/// The application's context in these tests: a greeting it holds, and how
/// many times a handler ran.
struct Context {
    greeting: &'static str,
    ran: AtomicUsize,
}

/// What the context's greeting is handed over as.
#[derive(Clone)]
struct Greeting(&'static str);

impl Holds<Greeting> for Context {
    fn part(&self) -> Greeting {
        Greeting(self.greeting)
    }
}

/// An application of the test context with no route.
fn app() -> App<Context> {
    App::new(Context {
        greeting: "hello",
        ran: AtomicUsize::new(0),
    })
}

/// The answer of `app` to `request`, which its handlers answer at once.
fn answered(app: &App<Context>, request: Request<Vec<u8>>) -> Response {
    let Poll::Ready(response) = poll_once(app.answer(request)) else {
        panic!("a handler that answers at once answers when it is first polled");
    };
    response
}

/// A request of `method` to `uri` with `body`.
fn request(method: Method, uri: &str, body: &[u8]) -> Request<Vec<u8>> {
    Request::builder()
        .method(method)
        .uri(uri)
        .body(body.to_vec())
        .unwrap()
}

async fn greet(Part(greeting): Part<Greeting>, path: Path) -> String {
    format!("{} {}", greeting.0, path.get("name").unwrap_or_default())
}

async fn count(context: Arc<Context>) -> StatusCode {
    context.ran.fetch_add(1, Ordering::SeqCst);
    StatusCode::ACCEPTED
}

async fn page(query: Query) -> Result<String, Refusal> {
    let page: u32 = query.parse("page")?;
    Ok(format!("page {page}"))
}

async fn echo(Text(text): Text) -> String {
    text
}

async fn size(Body(bytes): Body) -> String {
    bytes.len().to_string()
}

async fn nothing() {}

#[test]
fn a_route_s_handler_answers_with_what_it_takes() {
    let app = app()
        .get("/greet/{name}", greet)
        .unwrap()
        .get("/page", page)
        .unwrap()
        .post("/echo", echo)
        .unwrap()
        .put("/size", size)
        .unwrap();
    let greeted = answered(&app, request(Method::GET, "/greet/caf%C3%A9", b""));
    assert_eq!(greeted.status(), StatusCode::OK);
    assert_eq!(greeted.body(), "hello café".as_bytes());
    let paged = answered(&app, request(Method::GET, "/page?page=3", b""));
    assert_eq!(paged.body(), b"page 3");
    let echoed = answered(&app, request(Method::POST, "/echo", b"said"));
    assert_eq!(echoed.body(), b"said");
    let sized = answered(&app, request(Method::PUT, "/size", &[0; 5]));
    assert_eq!(sized.body(), b"5");
}

#[test]
fn a_handler_is_given_the_context_whole() {
    let app = app().patch("/count", count).unwrap();
    let response = answered(&app, request(Method::PATCH, "/count", b""));
    assert_eq!(response.status(), StatusCode::ACCEPTED);
    assert_eq!(app.context().ran.load(Ordering::SeqCst), 1);
}

#[test]
fn a_handler_of_no_argument_answers_and_one_may_be_a_closure() {
    let app = app()
        .delete("/nothing", nothing)
        .unwrap()
        .get("/closure", |Part(greeting): Part<Greeting>| async move {
            greeting.0
        })
        .unwrap();
    let response = answered(&app, request(Method::DELETE, "/nothing", b""));
    assert_eq!(response.status(), StatusCode::NO_CONTENT);
    let closure = answered(&app, request(Method::GET, "/closure", b""));
    assert_eq!(closure.body(), b"hello");
}

#[test]
fn an_argument_that_cannot_be_taken_answers_and_the_handler_does_not_run() {
    let ran = |text: Text, _: Arc<Context>| async move { text.0 };
    let app = app()
        .post("/text/{id}", ran)
        .unwrap()
        .get("/greet/{name}", greet)
        .unwrap()
        .get("/page", page)
        .unwrap();
    let binary = answered(&app, request(Method::POST, "/text/1", &[0xFF]));
    assert_eq!(binary.status(), StatusCode::BAD_REQUEST);
    assert!(binary.body().is_empty());
    let undecoded = answered(&app, request(Method::GET, "/greet/%FF", b""));
    assert_eq!(undecoded.status(), StatusCode::BAD_REQUEST);
    let unpaged = answered(&app, request(Method::GET, "/page", b""));
    assert_eq!(unpaged.status(), StatusCode::BAD_REQUEST);
    let unread = answered(&app, request(Method::GET, "/page?page=two", b""));
    assert_eq!(unread.status(), StatusCode::BAD_REQUEST);
}

#[test]
fn a_path_no_route_matches_is_not_found_and_another_method_is_not_allowed() {
    let app = app()
        .get("/greet/{name}", greet)
        .unwrap()
        .post("/greet/{name}", greet)
        .unwrap();
    let missing = answered(&app, request(Method::GET, "/nowhere", b""));
    assert_eq!(missing.status(), StatusCode::NOT_FOUND);
    assert!(missing.headers().get(ALLOW).is_none());
    let unallowed = answered(&app, request(Method::DELETE, "/greet/a", b""));
    assert_eq!(unallowed.status(), StatusCode::METHOD_NOT_ALLOWED);
    assert_eq!(unallowed.headers().get(ALLOW).unwrap(), "GET, HEAD, POST");
}

#[test]
fn a_head_is_answered_as_its_get_with_no_body() {
    let app = app().get("/greet/{name}", greet).unwrap();
    let response = answered(&app, request(Method::HEAD, "/greet/a", b""));
    assert_eq!(response.status(), StatusCode::OK);
    assert!(response.body().is_empty());
    assert_eq!(
        response.headers().get(http::header::CONTENT_TYPE).unwrap(),
        "text/plain; charset=utf-8"
    );
}

#[test]
fn a_target_in_absolute_form_is_routed_by_its_path() {
    let app = app().get("/greet/{name}", greet).unwrap();
    let response = answered(&app, request(Method::GET, "https://example.com/greet/b?x=1", b""));
    assert_eq!(response.body(), b"hello b");
}

#[test]
fn a_body_of_any_kind_the_host_read_is_taken_whole() {
    let app = app().put("/size", size).unwrap();
    let request = Request::builder()
        .method(Method::PUT)
        .uri("/size")
        .body("four")
        .unwrap();
    let Poll::Ready(response) = poll_once(app.answer(request)) else {
        panic!("the handler answers at once");
    };
    assert_eq!(response.body(), b"4");
}

#[test]
fn the_routes_are_listed_in_the_order_they_were_added_and_a_bad_one_refused() {
    let app = app()
        .post("/b/{id}", greet)
        .unwrap()
        .get("/a", nothing)
        .unwrap();
    let listed: Vec<(&str, &str)> = app
        .routes()
        .map(|(method, template)| (method.as_str(), template.as_str()))
        .collect();
    assert_eq!(listed, [("POST", "/b/{id}"), ("GET", "/a")]);
    assert_eq!(format!("{app:?}"), "App { routes: 2, .. }");
    let refused = app.get("/a", nothing).unwrap_err();
    assert_eq!(refused.kind(), "repeated");
    let template = App::new(()).route(Method::GET, "/{", nothing).unwrap_err();
    assert_eq!(template.kind(), "template");
}

#[test]
fn an_application_s_answer_can_be_sent_to_another_thread() {
    fn sendable<T: Send>(_: &T) {}
    let app = app().get("/greet/{name}", greet).unwrap();
    let answering = app.answer(request(Method::GET, "/greet/a", b""));
    sendable(&answering);
    let Poll::Ready(response) = poll_once(answering) else {
        panic!("the handler answers at once");
    };
    assert_eq!(response.status(), StatusCode::OK);
}
