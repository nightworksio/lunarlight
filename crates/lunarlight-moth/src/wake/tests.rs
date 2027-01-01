use std::time::{Duration, UNIX_EPOCH};

use http::Request;

use super::*;
use crate::testing::answered;
use crate::{App, Refusal};

/// The instant a minute past the epoch.
fn minute() -> SystemTime {
    UNIX_EPOCH.checked_add(Duration::from_secs(60)).unwrap()
}

/// An answer of `length` bytes that wakes `merge` a minute past the epoch.
fn queued(length: usize) -> Response {
    let mut answer = Response::new(vec![b'q'; length]);
    answer
        .headers_mut()
        .insert("content-type", http::HeaderValue::from_static("text/plain"));
    Wake::at("merge", minute()).on(&mut answer);
    answer
}

#[test]
fn a_wake_names_its_job_and_its_instant() {
    let wake = Wake::at("merge", minute());
    assert_eq!(wake.job(), "merge");
    assert_eq!(wake.instant(), minute());
}

#[test]
fn a_wake_fires_at_its_instant_or_at_once_where_that_has_passed() {
    let wake = Wake::at("merge", minute());
    assert_eq!(wake.fires_at(UNIX_EPOCH), minute());
    assert_eq!(wake.fires_at(minute()), minute());
    let later = minute() + Duration::from_secs(1);
    assert_eq!(wake.fires_at(later), later);
}

#[test]
fn a_host_that_waits_for_no_instant_names_the_job_it_does_not_run() {
    let (lines, sink) = crate::log::kept();
    let app = App::new(()).log(move |line: &lunarlight_log::Line| sink.write(line));
    app.unwoken(&Wake::at("merge", minute()));
    let lines = lines.lock().unwrap();
    let [line] = lines.as_slice() else {
        panic!("one line is logged: {lines:?}");
    };
    assert_eq!(line.level(), lunarlight_log::Level::Warning);
    assert_eq!(
        line.text(),
        "the job `merge` was to be woken, and is not: its host waits for no instant"
    );
    assert_eq!(
        line.attributes(),
        [("moth.job.name", lunarlight_trace::Value::from("merge"))]
    );
}

#[test]
fn the_last_wake_put_on_an_answer_is_the_one_taken_off() {
    let mut response = Response::default();
    Wake::at("merge", minute()).on(&mut response);
    Wake::at("tidy", minute()).on(&mut response);
    assert_eq!(Wake::taken(&mut response), Some(Wake::at("tidy", minute())));
    assert_eq!(Wake::taken(&mut response), None);
}

#[test]
fn a_wake_a_handler_puts_on_its_answer_reaches_the_host() {
    let app = App::new(()).post("/merge", || async { queued(6) }).unwrap();
    let request = Request::post("/merge").body(Vec::new()).unwrap();
    let mut response = answered(&app, request);
    assert_eq!(response.body(), b"qqqqqq");
    assert_eq!(
        Wake::taken(&mut response),
        Some(Wake::at("merge", minute()))
    );
}

#[test]
fn an_answer_the_pipeline_writes_in_the_handler_s_place_wakes_nothing() {
    let app = App::new(())
        .post("/merge", || async { Err::<Response, _>(Refusal::NotFound) })
        .unwrap();
    let request = Request::post("/merge").body(Vec::new()).unwrap();
    let mut response = answered(&app, request);
    assert_eq!(response.status(), 404);
    assert_eq!(Wake::taken(&mut response), None);
}

/// Packing writes a new body into the answer and keeps the rest of it, so
/// the wake beside it is kept.
#[cfg(feature = "compression")]
#[test]
fn a_wake_is_kept_on_an_answer_the_pipeline_packs() {
    let app = App::new(())
        .post("/merge", || async { queued(4096) })
        .unwrap();
    let request = Request::post("/merge")
        .header("accept-encoding", "gzip")
        .body(Vec::new())
        .unwrap();
    let mut response = answered(&app, request);
    assert_eq!(response.headers()["content-encoding"], "gzip");
    assert_eq!(
        Wake::taken(&mut response),
        Some(Wake::at("merge", minute()))
    );
}
