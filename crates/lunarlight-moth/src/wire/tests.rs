use std::time::Duration;

use http::header::{CONTENT_TYPE, RETRY_AFTER};
use http::{HeaderMap, StatusCode};
use lunarlight_problem::Problem;

use super::*;
use crate::answer::Response;
use crate::testing::answered;
use crate::{Refusal, Stage};

lunarlight_problem::codes! {
    index: "https://acme.example/errors",
    CLOSED = "ACME-1" { status: 503, title: "Closed", docs: "Come back later." }
}

/// A form of what happened alone, of the media type it is made with.
struct Ours(&'static str);

impl Wire for Ours {
    fn media(&self) -> &str {
        self.0
    }

    fn document(&self, problem: &Problem) -> String {
        format!("<{}>", problem.what())
    }
}

async fn shop() -> Result<(), Problem> {
    let closed = Problem::new(CLOSED, "It is closed.", "No orders.", "Come back.");
    let closed = closed.with_retry_after(Duration::from_secs(9));
    Err(closed.with_detail("closed at 18:00"))
}

fn asked(app: App<()>, path: &str) -> Response {
    let app = app.get("/", shop).unwrap();
    let request = http::Request::get(path).body(Vec::new()).unwrap();
    answered(&app, request)
}

fn media(headers: &HeaderMap) -> Option<&[u8]> {
    headers.get(CONTENT_TYPE).map(http::HeaderValue::as_bytes)
}

#[test]
fn a_problem_is_written_in_the_form_the_application_chose() {
    let response = asked(App::new(()).wire(Ours("application/json")), "/");
    assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(response.body(), b"<It is closed.>");
    assert_eq!(media(response.headers()), Some(&b"application/json"[..]));
    assert_eq!(response.headers().get(RETRY_AFTER).unwrap(), "9");
}

#[test]
fn a_refusal_of_a_code_is_a_problem_in_that_form_and_one_of_none_is_a_document() {
    let coded = |refusal: &Refusal| matches!(refusal, Refusal::NotFound).then_some(CLOSED);
    let app = App::new(()).wire(Ours("application/json")).codes(coded);
    let response = asked(app, "/none");
    assert_eq!(
        response.body(),
        b"<Nothing is found at the request's path.>"
    );
    let blank = asked(App::new(()).wire(Ours("application/json")), "/none");
    assert_eq!(
        media(blank.headers()),
        Some(&b"application/problem+json"[..])
    );
}

#[test]
fn a_media_type_no_header_holds_is_left_out() {
    let response = asked(App::new(()).wire(Ours("a\nb")), "/");
    assert_eq!(response.body(), b"<It is closed.>");
    assert_eq!(media(response.headers()), None);
}

#[test]
fn an_application_without_problems_answers_by_the_status_alone() {
    let app = App::new(()).wire(Ours("application/json"));
    let response = asked(app.without(Stage::Problems), "/");
    assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(response.body(), b"");
}
