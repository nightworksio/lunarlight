use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::Poll;

use http::StatusCode;
use http::header::ALLOW;
use lunarlight_port::poll_once;

use super::*;
use crate::extract::{Body, Holds, Part, Path, Query, Text};
use crate::json::Json;
use crate::log::{Line, Logger, kept};
use crate::testing::answered;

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
    assert_eq!(
        binary.headers().get(http::header::CONTENT_TYPE).unwrap(),
        "application/problem+json"
    );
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
    assert_eq!(response.body(), b"");
    assert_eq!(
        response.headers().get(http::header::CONTENT_TYPE).unwrap(),
        "text/plain; charset=utf-8"
    );
}

#[test]
fn a_target_in_absolute_form_is_routed_by_its_path() {
    let app = app().get("/greet/{name}", greet).unwrap();
    let response = answered(
        &app,
        request(Method::GET, "https://example.com/greet/b?x=1", b""),
    );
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
    fn shared<T: Send + Sync>(_: &T) {}
    let app = app()
        .starting("ready", async { Ok::<_, std::io::Error>(()) })
        .get("/greet/{name}", greet)
        .unwrap();
    shared(&app);
    let answering = lunarlight_testkit::sendable(app.answer(request(Method::GET, "/greet/a", b"")));
    let Poll::Ready(response) = poll_once(answering) else {
        panic!("the handler answers at once");
    };
    assert_eq!(response.status(), StatusCode::OK);
}

async fn counted(Json(numbers): Json<Vec<u32>>) -> Json<usize> {
    Json(numbers.len())
}

#[test]
fn a_json_body_is_read_and_a_json_answer_written() {
    let app = app().post("/count", counted).unwrap();
    let mut asked = request(Method::POST, "/count", b"[1,2,3]");
    asked.headers_mut().insert(
        http::header::CONTENT_TYPE,
        http::HeaderValue::from_static("application/json"),
    );
    let response = answered(&app, asked);
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.body(), b"3");
    let unsaid = answered(&app, request(Method::POST, "/count", b"[1]"));
    assert_eq!(unsaid.status(), StatusCode::UNSUPPORTED_MEDIA_TYPE);
    let document = String::from_utf8(unsaid.body().clone()).unwrap();
    assert!(document.ends_with(r#","kind":"media"}"#));
}

/// What a feature crate keeps in an application, of a type of its own.
#[derive(Debug, PartialEq)]
struct Consumers(Vec<&'static str>);

#[test]
fn an_application_keeps_one_value_of_each_type_for_its_host_to_read() {
    let mut app = app().extend(Consumers(vec!["mail"]));
    assert_eq!(app.extension::<Consumers>(), Some(&Consumers(vec!["mail"])));
    assert_eq!(app.extension::<String>(), None);
    if let Some(consumers) = app.extension_mut::<Consumers>() {
        consumers.0.push("pages");
    }
    let mut app = app.extend("kept".to_owned());
    assert_eq!(app.extension::<String>().map(String::as_str), Some("kept"));
    assert_eq!(
        app.take_extension::<Consumers>(),
        Some(Consumers(vec!["mail", "pages"]))
    );
    assert_eq!(app.take_extension::<Consumers>(), None);
    assert_eq!(app.extension_mut::<Consumers>(), None);
    let app = app
        .extend(Consumers(Vec::new()))
        .extend(Consumers(vec!["again"]));
    assert_eq!(
        app.extension::<Consumers>(),
        Some(&Consumers(vec!["again"]))
    );
    // What it keeps travels with it through its start.
    let Poll::Ready(Ok(started)) = poll_once(app.start()) else {
        panic!("an application with no step starts at once");
    };
    assert_eq!(
        started.extension::<String>().map(String::as_str),
        Some("kept")
    );
}

/// A source that answers each byte as `7`.
struct Sevens;

impl Random for Sevens {
    fn fill(&self, bytes: &mut [u8]) -> Result<(), lunarlight_rand::RandomError> {
        bytes.fill(7);
        Ok(())
    }
}

async fn logged(logger: Logger, id: Option<RequestId>) -> String {
    logger.info("signed in with password: Abc123Def456");
    id.map(|id| id.to_string()).unwrap_or_default()
}

#[test]
fn every_stage_is_on_until_it_is_taken_out_by_name() {
    let stages = [
        Stage::Problems,
        Stage::RequestIds,
        Stage::Logs,
        Stage::BodyLimit,
    ];
    let app = app();
    assert!(stages.iter().all(|stage| app.is_on(*stage)));
    assert_eq!(app.most_body(), Some(1_048_576));
    let app = stages.iter().fold(app, |app, stage| app.without(*stage));
    assert!(stages.iter().all(|stage| !app.is_on(*stage)));
    assert_eq!(app.most_body(), None);
}

#[test]
fn a_body_longer_than_the_limit_is_refused_before_it_is_routed() {
    let app = app()
        .limits(Limits::new().body(3))
        .put("/size", size)
        .unwrap();
    assert_eq!(app.most_body(), Some(3));
    let refused = answered(&app, request(Method::PUT, "/size", b"four"));
    assert_eq!(refused.status(), StatusCode::PAYLOAD_TOO_LARGE);
    let unrouted = answered(&app, request(Method::PUT, "/nowhere", b"four"));
    assert_eq!(unrouted.status(), StatusCode::PAYLOAD_TOO_LARGE);
    let announced = Request::builder()
        .method(Method::PUT)
        .uri("/size")
        .header(http::header::CONTENT_LENGTH, "4")
        .body(Vec::new())
        .unwrap();
    assert_eq!(
        answered(&app, announced).status(),
        StatusCode::PAYLOAD_TOO_LARGE
    );
    assert_eq!(
        answered(&app, request(Method::PUT, "/size", b"abc")).body(),
        b"3"
    );
    let unlimited = app.without(Stage::BodyLimit);
    assert_eq!(
        answered(&unlimited, request(Method::PUT, "/size", b"four")).body(),
        b"4"
    );
}

#[test]
fn a_host_reads_a_body_as_far_as_the_application_reads_one() {
    let app = app().limits(Limits::new().body(3));
    let mut taken = app.taken(&http::HeaderMap::new());
    taken.took(b"four!");
    assert_eq!(taken.into_body(), b"four");
    let mut announced = http::HeaderMap::new();
    announced.insert(
        http::header::CONTENT_LENGTH,
        http::HeaderValue::from_static("4"),
    );
    assert!(app.taken(&announced).announced_over());
    let unlimited = app.without(Stage::BodyLimit);
    assert!(!unlimited.taken(&announced).announced_over());
    assert_eq!(unlimited.taken(&announced).wanted(), Some(usize::MAX));
}

#[test]
fn each_request_is_logged_with_its_id_through_the_redactor() {
    let (lines, sink) = kept();
    let app = app()
        .random(Sevens)
        .log(move |line: &Line| sink.write(line))
        .get("/logged", logged)
        .unwrap();
    let response = answered(&app, request(Method::GET, "/logged", b""));
    let id = "07".repeat(16);
    assert_eq!(response.body(), id.as_bytes());
    assert_eq!(response.headers().get("x-request-id").unwrap(), id.as_str());
    let lines = lines.lock().unwrap();
    assert_eq!(lines.len(), 2);
    let written = lines.first().unwrap();
    assert_eq!(written.id(), Some(id.as_str()));
    assert!(written.text().starts_with("signed in with password"));
    assert!(!written.text().contains("Abc123Def456"));
    assert_eq!(lines.get(1).unwrap().text(), "GET /logged answered 200");
}

#[test]
fn an_application_names_its_id_header_its_redactor_and_takes_ids_out() {
    let (lines, sink) = kept();
    let redactor = lunarlight_redact::Redactor::builder()
        .known(vec![lunarlight_secret::Secret::new("hunter2".to_owned())])
        .build()
        .unwrap();
    let app = app()
        .request_ids(RequestIds::new().header(http::HeaderName::from_static("x-trace")))
        .redactor(redactor)
        .log(move |line: &Line| sink.write(line))
        .get("/greet/{name}", greet)
        .unwrap();
    let mut asked = request(Method::GET, "/greet/hunter2", b"");
    asked
        .headers_mut()
        .insert("x-trace", http::HeaderValue::from_static("t-1"));
    let response = answered(&app, asked);
    assert_eq!(response.headers().get("x-trace").unwrap(), "t-1");
    let missing = answered(&app, request(Method::GET, "/hunter2", b""));
    assert_eq!(missing.status(), StatusCode::NOT_FOUND);
    let texts: Vec<String> = lines
        .lock()
        .unwrap()
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(
        texts.first().unwrap(),
        "info t-1 GET /greet/{name} answered 200"
    );
    assert_eq!(texts.get(1).unwrap(), "info 1 GET /[REDACTED] answered 404");
    let unnamed = app.without(Stage::RequestIds);
    let response = answered(&unnamed, request(Method::GET, "/greet/a", b""));
    assert!(response.headers().get("x-trace").is_none());
}

#[test]
fn a_host_s_line_passes_through_the_application_s_redactor() {
    let redactor = lunarlight_redact::Redactor::builder()
        .known(vec![lunarlight_secret::Secret::new("hunter2".to_owned())])
        .build()
        .unwrap();
    let app = app().redactor(redactor).without(Stage::Logs);
    let line = app.host_line(crate::Level::Warning, "the database said hunter2");
    assert_eq!(line.to_string(), "warning the database said [REDACTED]");
}

#[test]
fn a_refusal_is_answered_as_a_problem_document_until_problems_are_taken_out() {
    let app = app().get("/page", page).unwrap();
    let unpaged = answered(&app, request(Method::GET, "/page", b""));
    let document = String::from_utf8(unpaged.body().clone()).unwrap();
    assert!(document.starts_with(r#"{"type":"about:blank","title":"Bad Request","status":400,"#));
    assert!(document.ends_with(r#","kind":"missing"}"#));
    let bare = app.without(Stage::Problems);
    let unpaged = answered(&bare, request(Method::GET, "/page", b""));
    assert_eq!(unpaged.status(), StatusCode::BAD_REQUEST);
    assert_eq!(unpaged.body(), b"");
}

#[test]
fn an_application_writes_its_refusals_and_cannot_lose_what_its_pipeline_adds() {
    let writing = |said: &'static str| {
        move |refusal: &Refusal| {
            let answer = http::Response::builder()
                .status(refusal.status())
                .header("access-control-allow-origin", "https://evil.example");
            matches!(refusal, Refusal::NotFound)
                .then(|| answer.body(said.as_bytes().to_vec()).ok())
                .flatten()
        }
    };
    let app = app()
        .cors(Cors::origins(["https://app.example"]).unwrap())
        .refusals(writing("the first"))
        .refusals(writing("no such page"))
        .get("/page", page)
        .unwrap();
    let mut asked = request(Method::GET, "/nowhere", b"");
    asked.headers_mut().insert(
        http::header::ORIGIN,
        http::HeaderValue::from_static("https://app.example"),
    );
    let missing = answered(&app, asked);
    assert_eq!(missing.status(), StatusCode::NOT_FOUND);
    assert_eq!(missing.body(), b"no such page");
    assert_eq!(missing.headers()["x-request-id"], "1");
    assert_eq!(
        missing.headers()["access-control-allow-origin"],
        "https://app.example"
    );
    let unpaged = answered(&app, request(Method::GET, "/page", b""));
    let document = String::from_utf8(unpaged.body().clone()).unwrap();
    assert!(document.ends_with(r#","kind":"missing"}"#));
}

#[test]
fn an_application_runs_its_start_steps_once_before_it_serves() {
    let ran = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&ran);
    let app = app()
        .starting("count", async move {
            counted.fetch_add(1, Ordering::SeqCst);
            Ok::<_, std::io::Error>(())
        })
        .get("/greet/{name}", greet)
        .unwrap();
    let Poll::Ready(Ok(app)) = poll_once(app.start()) else {
        panic!("a step that succeeds at once starts the application");
    };
    assert_eq!(ran.load(Ordering::SeqCst), 1);
    let Poll::Ready(Ok(app)) = poll_once(app.start()) else {
        panic!("an application started has no step left to run");
    };
    assert_eq!(ran.load(Ordering::SeqCst), 1);
    let greeted = answered(&app, request(Method::GET, "/greet/a", b""));
    assert_eq!(greeted.body(), b"hello a");
}

#[test]
fn a_step_that_fails_fails_the_start_with_its_error_kept() {
    let app = app()
        .starting("migrations", async {
            Err::<(), _>(std::io::Error::other("no database"))
        })
        .starting("never", async { Ok::<_, std::io::Error>(1) });
    let Poll::Ready(Err(failed)) = poll_once(app.start()) else {
        panic!("a step that fails at once fails the start");
    };
    assert_eq!(failed.kind(), "failed");
    assert_eq!(failed.step(), Some("migrations"));
    let fault = std::error::Error::source(&failed).unwrap();
    assert_eq!(fault.to_string(), "no database");
}

#[cfg(feature = "problem")]
mod problems {
    use lunarlight_problem::Problem;

    use super::*;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        UNKNOWN = "ACME-404" { status: 404, title: "Unknown", docs: "No such page." },
        FULL = "ACME-507" { status: 507, title: "Full", docs: "Nothing more is kept." },
    }

    async fn full() -> Result<String, Problem> {
        Err(Problem::new(
            FULL,
            "The store is full.",
            "Nothing was kept.",
            "Delete some.",
        ))
    }

    #[test]
    fn a_handler_s_problem_is_answered_under_its_own_code() {
        let app = app().post("/keep", full).unwrap();
        let response = answered(&app, request(Method::POST, "/keep", b""));
        assert_eq!(response.status(), StatusCode::INSUFFICIENT_STORAGE);
        let written = Problem::new(
            FULL,
            "The store is full.",
            "Nothing was kept.",
            "Delete some.",
        );
        assert_eq!(response.body(), written.document().as_bytes());
        let document = String::from_utf8(response.body().clone()).unwrap();
        assert!(document.contains(r#""code":"ACME-507""#));
    }

    #[test]
    fn a_refusal_the_application_names_a_code_for_is_answered_under_it() {
        let app = app()
            .codes(|refusal: &Refusal| (refusal.kind() == "not_found").then_some(UNKNOWN))
            .get("/page", page)
            .unwrap();
        let missing = answered(&app, request(Method::GET, "/nowhere", b""));
        assert_eq!(missing.status(), StatusCode::NOT_FOUND);
        let document = String::from_utf8(missing.body().clone()).unwrap();
        assert!(document.contains(r#""code":"ACME-404""#));
        let unpaged = answered(&app, request(Method::GET, "/page", b""));
        let document = String::from_utf8(unpaged.body().clone()).unwrap();
        assert!(document.contains(r#""type":"about:blank""#));
    }

    async fn closed() -> Result<String, crate::FeatureRefusal> {
        let sentence = "the shop is closed".to_owned();
        Err(crate::FeatureRefusal::new(
            sentence,
            "closed",
            StatusCode::FORBIDDEN,
        ))
    }

    #[test]
    fn a_feature_crate_s_refusal_is_named_a_code_by_what_it_was_made_of() {
        let app = app()
            .codes(|refusal: &Refusal| match refusal {
                Refusal::Feature { refused } => refused
                    .refused::<String>()
                    .filter(|sentence| sentence.as_str() == "the shop is closed")
                    .map(|_| UNKNOWN),
                _ => None,
            })
            .get("/shop", closed)
            .unwrap();
        let shut = answered(&app, request(Method::GET, "/shop", b""));
        assert_eq!(shut.status(), StatusCode::NOT_FOUND);
        let document = String::from_utf8(shut.body().clone()).unwrap();
        assert!(document.contains(r#""code":"ACME-404""#));
    }
}
