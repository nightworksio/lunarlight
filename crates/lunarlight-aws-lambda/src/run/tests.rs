use lunarlight_http::{Headers, Method, Response, UnansweredKind};
use lunarlight_secret::SecretText;
use lunarlight_testkit::{ScriptedHttp, answered};

use super::*;
use crate::invocation::Invocation;

const API: &str = "http://127.0.0.1:9001/2018-06-01/runtime";

fn runtime() -> Runtime {
    Runtime::new("127.0.0.1:9001").unwrap()
}

fn next() -> String {
    format!("{API}/invocation/next")
}

/// What the runtime API hands over for the invocation `id`, of `event`.
fn invocation(id: &str, event: &str) -> Response {
    let headers = Headers::received([
        ("Lambda-Runtime-Aws-Request-Id", id),
        ("Lambda-Runtime-Deadline-Ms", "1542409706888"),
    ]);
    Response::new(200, headers, event)
}

fn accepted() -> Response {
    Response::new(202, Headers::new(), r#"{"status":"OK"}"#)
}

/// Answers every event with itself, or fails one that is `"fail"`.
struct Echo;

impl Function for Echo {
    fn invoked(
        &self,
        invocation: Invocation,
    ) -> impl Future<Output = Result<SecretText, Failure>> + Send {
        let event = String::from_utf8_lossy(invocation.event()).into_owned();
        core::future::ready(if event == r#""fail""# {
            Err(Failure::new("Function.Failed", "it was asked to"))
        } else {
            Ok(SecretText::plain(event))
        })
    }
}

/// The path of each request `http` was sent, after the runtime API's, and
/// its body.
fn sent(http: &ScriptedHttp) -> Vec<(String, String)> {
    http.sent()
        .iter()
        .map(|request| {
            let url = request.url.expose().as_str().to_owned();
            let path = url.strip_prefix(API).unwrap_or(&url).to_owned();
            (path, String::from_utf8(request.body.clone()).unwrap())
        })
        .collect()
}

#[test]
fn each_invocation_is_answered_at_its_own_id_until_the_runtime_api_is_gone() {
    let http = ScriptedHttp::default()
        .answering(Method::Get, next(), invocation("request-1", r#"{"n":1}"#))
        .answering(
            Method::Post,
            format!("{API}/invocation/request-1/response"),
            accepted(),
        )
        .answering(Method::Get, next(), invocation("request-2", r#""fail""#))
        .answering(
            Method::Post,
            format!("{API}/invocation/request-2/error"),
            accepted(),
        )
        .answering(Method::Get, next(), invocation("request-3", "[]"))
        .answering(
            Method::Post,
            format!("{API}/invocation/request-3/response"),
            accepted(),
        )
        .unreached(Method::Get, next());
    let stopped = answered(run(&runtime(), &http, &Echo)).unwrap();
    assert_eq!(stopped.kind(), "unreachable");
    let failed = Failure::new("Function.Failed", "it was asked to").written();
    assert_eq!(
        sent(&http),
        [
            ("/invocation/next".to_owned(), String::new()),
            (
                "/invocation/request-1/response".to_owned(),
                r#"{"n":1}"#.to_owned()
            ),
            ("/invocation/next".to_owned(), String::new()),
            ("/invocation/request-2/error".to_owned(), failed),
            ("/invocation/next".to_owned(), String::new()),
            ("/invocation/request-3/response".to_owned(), "[]".to_owned()),
            ("/invocation/next".to_owned(), String::new()),
        ]
    );
    http.finish().unwrap();
}

#[test]
fn a_wait_that_timed_out_is_asked_again() {
    let http = ScriptedHttp::default()
        .failing(Method::Get, next(), UnansweredKind::TimedOut)
        .failing(Method::Get, next(), UnansweredKind::TimedOut)
        .answering(Method::Get, next(), invocation("request-1", "1"))
        .answering(
            Method::Post,
            format!("{API}/invocation/request-1/response"),
            accepted(),
        )
        .answering(Method::Get, next(), Response::new(500, Headers::new(), ""));
    let stopped = answered(run(&runtime(), &http, &Echo)).unwrap();
    assert_eq!(stopped, RunError::Refused(500));
    assert_eq!(http.sent().len(), 5);
    http.finish().unwrap();
}

#[test]
fn a_step_takes_one_invocation_and_answers_it() {
    let http = ScriptedHttp::default()
        .answering(Method::Get, next(), invocation("request-1", "1"))
        .answering(
            Method::Post,
            format!("{API}/invocation/request-1/response"),
            accepted(),
        );
    assert_eq!(answered(step(&runtime(), &http, &Echo)).unwrap(), Ok(()));
    http.finish().unwrap();
    let http = ScriptedHttp::default().failing(Method::Get, next(), UnansweredKind::TimedOut);
    assert_eq!(answered(step(&runtime(), &http, &Echo)).unwrap(), Ok(()));
    http.finish().unwrap();
}

#[test]
fn an_answer_the_runtime_api_refuses_is_followed_by_a_failure_that_says_so() {
    let http = ScriptedHttp::default()
        .answering(Method::Get, next(), invocation("request-1", "1"))
        .answering(
            Method::Post,
            format!("{API}/invocation/request-1/response"),
            Response::new(413, Headers::new(), ""),
        )
        .answering(
            Method::Post,
            format!("{API}/invocation/request-1/error"),
            accepted(),
        );
    assert_eq!(answered(step(&runtime(), &http, &Echo)).unwrap(), Ok(()));
    let posted = http.sent();
    let refused = Failure::refused(413);
    assert_eq!(posted[2].body, refused.written().into_bytes());
    let kind = posted[2].headers.get("Lambda-Runtime-Function-Error-Type");
    assert_eq!(
        kind.map(|value| value.expose().as_str().to_owned())
            .as_deref(),
        Some("Runtime.RefusedAnswer")
    );
    http.finish().unwrap();
}

#[test]
fn an_answer_that_was_lost_is_let_go_and_an_error_of_the_runtime_api_stops() {
    let lost = ScriptedHttp::default()
        .answering(Method::Get, next(), invocation("request-1", "1"))
        .failing(
            Method::Post,
            format!("{API}/invocation/request-1/response"),
            UnansweredKind::Broken,
        );
    assert_eq!(answered(step(&runtime(), &lost, &Echo)).unwrap(), Ok(()));
    lost.finish().unwrap();
    let broken = ScriptedHttp::default()
        .answering(Method::Get, next(), invocation("request-1", "1"))
        .answering(
            Method::Post,
            format!("{API}/invocation/request-1/response"),
            Response::new(500, Headers::new(), ""),
        );
    assert_eq!(
        answered(step(&runtime(), &broken, &Echo)).unwrap(),
        Err(RunError::Refused(500))
    );
    broken.finish().unwrap();
    let failing = ScriptedHttp::default()
        .answering(Method::Get, next(), invocation("request-1", r#""fail""#))
        .answering(
            Method::Post,
            format!("{API}/invocation/request-1/error"),
            Response::new(500, Headers::new(), ""),
        );
    assert_eq!(
        answered(step(&runtime(), &failing, &Echo)).unwrap(),
        Err(RunError::Refused(500))
    );
    failing.finish().unwrap();
}

#[test]
fn an_invocation_that_cannot_be_read_is_answered_with_why_and_not_handed_on() {
    let headers = Headers::received([
        ("Lambda-Runtime-Aws-Request-Id", "request-1"),
        ("Lambda-Runtime-Deadline-Ms", "soon"),
    ]);
    let http = ScriptedHttp::default()
        .answering(Method::Get, next(), Response::new(200, headers, "1"))
        .answering(
            Method::Post,
            format!("{API}/invocation/request-1/error"),
            accepted(),
        );
    assert_eq!(answered(step(&runtime(), &http, &Echo)).unwrap(), Ok(()));
    let failure = Failure::unreadable(crate::RuntimeError::Deadline);
    assert_eq!(http.sent()[1].body, failure.written().into_bytes());
    http.finish().unwrap();
}

#[test]
fn an_invocation_without_an_id_stops_the_runtime_unanswered() {
    let http = ScriptedHttp::default().answering(
        Method::Get,
        next(),
        Response::new(200, Headers::new(), "{}"),
    );
    assert_eq!(
        answered(step(&runtime(), &http, &Echo)).unwrap(),
        Err(RunError::Unidentified)
    );
    assert_eq!(http.sent().len(), 1);
    http.finish().unwrap();
}

#[test]
fn a_function_that_could_not_start_says_so_once() {
    let failure = Failure::new("Runtime.ConfigInvalid", "the configuration is not TOML");
    let http =
        ScriptedHttp::default().answering(Method::Post, format!("{API}/init/error"), accepted());
    assert_eq!(
        answered(unstarted(&runtime(), &http, &failure)).unwrap(),
        Ok(Given::Accepted)
    );
    assert_eq!(http.sent()[0].body, failure.written().into_bytes());
    http.finish().unwrap();
    let http = ScriptedHttp::default().answering(
        Method::Post,
        format!("{API}/init/error"),
        Response::new(500, Headers::new(), ""),
    );
    assert_eq!(
        answered(unstarted(&runtime(), &http, &failure)).unwrap(),
        Err(RunError::Refused(500))
    );
    http.finish().unwrap();
}
