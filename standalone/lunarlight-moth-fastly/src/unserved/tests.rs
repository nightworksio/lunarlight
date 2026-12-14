use std::future;
use std::io;
use std::task::Poll;

use lunarlight_moth::App;
use lunarlight_port::poll_once;

use super::*;

/// The error of a start whose step `migrate` failed, quoting what it
/// connected to.
fn failed() -> StartError {
    let failing = future::ready(Err::<(), _>(io::Error::other("postgres://admin:hunter2@db")));
    let app = App::new(()).starting("migrate", failing);
    let Poll::Ready(Err(failed)) = poll_once(app.start()) else {
        panic!("a step that fails at once fails the start when it is first polled");
    };
    failed
}

#[test]
fn each_is_answered_with_its_status_and_no_body() {
    for (unserved, status) in [
        (Unserved::Unbuilt, 503),
        (Unserved::Unstarted(failed()), 503),
        (Unserved::StartWaiting, 500),
        (Unserved::Target, 400),
        (Unserved::Body, 400),
        (Unserved::AnswerWaiting, 500),
    ] {
        assert_eq!(unserved.status(), status, "{unserved}");
        let response = unserved.response();
        assert_eq!(response.status(), status, "{unserved}");
        assert!(response.body().is_empty());
        assert!(response.headers().is_empty());
    }
}

#[test]
fn each_says_why_and_names_no_value_of_the_request_or_of_a_step_s_error() {
    for (unserved, said) in [
        (Unserved::Unbuilt, "the application could not be built"),
        (
            Unserved::Unstarted(failed()),
            "the application did not start: the start step `migrate` failed",
        ),
        (
            Unserved::StartWaiting,
            "the application's start waited for what nothing here wakes",
        ),
        (Unserved::Target, "the request's URL is no URI the http crate reads"),
        (Unserved::Body, "the request's body broke off before it was read"),
        (
            Unserved::AnswerWaiting,
            "the application's answer waited for what nothing here wakes",
        ),
    ] {
        assert_eq!(unserved.to_string(), said);
        assert!(!format!("{unserved:?}").contains("hunter2"));
    }
}
