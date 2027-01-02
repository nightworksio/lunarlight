use std::sync::Arc;
use std::time::Duration;

use http::header::{CACHE_CONTROL, CONTENT_TYPE};
use http::{Method, Request};
use lunarlight_moth::{Incoming, TestHost, Wiring};
use lunarlight_redact::Redactor;
use lunarlight_testkit::{StoppedClock, answered};
use lunarlight_trace::{Metering, Temporality};

use super::*;
use crate::AppOtel;
use crate::testing::at;

/// A guard of the tests' own: a request that says `x-scraper: yes`, and
/// `401` for any other.
struct Scraper;

impl<C> Extract<C> for Scraper {
    type Refused = StatusCode;

    fn wiring() -> Wiring {
        Wiring::nothing()
    }

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, StatusCode> {
        match incoming.headers().get("x-scraper") {
            Some(value) if value == "yes" => Ok(Self),
            _ => Err(StatusCode::UNAUTHORIZED),
        }
    }
}

/// A handler that takes a tenth of a second, on the application's clock.
async fn slow(clock: Arc<StoppedClock>) -> &'static str {
    clock.advance(Duration::from_millis(100));
    "a note"
}

/// A meter of `temporality`, an application it measures, which answers
/// `/notes/{id}` and is scraped at `/metrics` past [`Scraper`], and the
/// host that runs it.
fn hosted(temporality: Temporality) -> (Meter, TestHost<StoppedClock>) {
    let clock = StoppedClock::at(at(0));
    let redactor = Redactor::builder().build().unwrap();
    let meter = Metering::new("notes", redactor, temporality).start(clock.clone());
    let app = App::new(clock.clone())
        .metered(&meter, clock)
        .get("/notes/{id}", slow)
        .unwrap()
        .prometheus::<Scraper>("/metrics", &meter)
        .unwrap();
    (meter, answered(TestHost::start(app)).unwrap().unwrap())
}

/// A `GET` of `uri`, with `x-scraper: yes` where `scraper`.
fn get(uri: &str, scraper: bool) -> Request<Vec<u8>> {
    let mut request = Request::builder()
        .method(Method::GET)
        .uri(uri)
        .header("host", "localhost");
    if scraper {
        request = request.header("x-scraper", "yes");
    }
    request.body(Vec::new()).unwrap()
}

#[test]
fn a_scrape_past_the_guard_is_answered_the_meter_s_text_which_no_cache_keeps() {
    let (meter, host) = hosted(Temporality::Cumulative);
    answered(host.answer(get("/notes/secret-token", false))).unwrap();
    let response = answered(host.answer(get("/metrics", true))).unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()[CONTENT_TYPE], PROMETHEUS);
    assert_eq!(response.headers()[CACHE_CONTROL], "no-store");
    let text = String::from_utf8(response.body().clone()).unwrap();
    assert!(text.contains("http_server_request_duration_count{"));
    assert!(text.contains("http_route=\"/notes/{id}\""));
    assert!(!text.contains("secret-token"));
    // What it answered is what the meter held as it was asked: the scrape
    // itself is measured once it is answered.
    assert_ne!(text, meter.prometheus());
}

#[test]
fn a_scrape_the_guard_refuses_is_answered_its_refusal_and_reads_nothing() {
    let (_, host) = hosted(Temporality::Cumulative);
    answered(host.answer(get("/notes/7", false))).unwrap();
    let response = answered(host.answer(get("/metrics", false))).unwrap();
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    assert!(!response.headers().contains_key(CACHE_CONTROL));
    assert!(!String::from_utf8_lossy(response.body()).contains("http_server"));
}

#[test]
fn a_scrape_of_a_delta_meter_takes_nothing_an_export_would_send() {
    let (meter, host) = hosted(Temporality::Delta);
    answered(host.answer(get("/notes/7", false))).unwrap();
    let scraped = answered(host.answer(get("/metrics", true))).unwrap();
    assert!(String::from_utf8_lossy(scraped.body()).contains("http_server_request_duration_count"));
    // The request and the scrape are both still there to be collected.
    let collected = meter.collect();
    assert_eq!(collected.len(), 1);
    assert_eq!(collected[0].points(), 2);
}

#[test]
fn a_scrape_before_anything_was_measured_is_answered_empty() {
    let (_, host) = hosted(Temporality::Cumulative);
    let response = answered(host.answer(get("/metrics", true))).unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.body(), &Vec::<u8>::new());
}

#[test]
fn a_template_that_cannot_be_routed_is_refused() {
    let clock = StoppedClock::at(at(0));
    let meter = Metering::new(
        "notes",
        Redactor::builder().build().unwrap(),
        Temporality::Cumulative,
    )
    .start(clock);
    let refused = App::new(()).prometheus::<Scraper>("metrics", &meter);
    assert_eq!(refused.unwrap_err().kind(), "template");
}
