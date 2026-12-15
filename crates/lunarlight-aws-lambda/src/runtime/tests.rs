use lunarlight_testkit::exchange::response as answered;

use super::*;

const NEXT: &str = "http://127.0.0.1:9001/2018-06-01/runtime/invocation/next";

fn runtime() -> Runtime {
    Runtime::new("127.0.0.1:9001").unwrap()
}

fn id(text: &str) -> RequestId {
    RequestId::new(text).unwrap()
}

fn unanswered(kind: UnansweredKind) -> Result<Response, HttpError> {
    Err(HttpError::new(
        kind,
        &SecretText::plain(NEXT),
        "the test says so",
    ))
}

fn exposed(request: &Request) -> Vec<(String, String)> {
    request
        .headers
        .iter()
        .map(|(name, value)| (name.clone(), value.expose().as_str().to_owned()))
        .collect()
}

#[test]
fn the_runtime_api_is_where_lambda_says_it_is() {
    assert_eq!(runtime().next().url.expose().as_str(), NEXT);
    let vars = |set: Option<&str>| {
        let set = set.map(str::to_owned);
        Runtime::from_vars(move |name| (name == RUNTIME_API).then(|| set.clone()).flatten())
    };
    assert_eq!(vars(Some("127.0.0.1:9001")), Ok(runtime()));
    assert_eq!(vars(None), Err(RuntimeError::Unset));
    assert_eq!(vars(Some("")), Err(RuntimeError::Unset));
    let ipv6 = Runtime::new("[::1]:9001").unwrap();
    assert_eq!(
        ipv6.next().url.expose().as_str(),
        "http://[::1]:9001/2018-06-01/runtime/invocation/next"
    );
    assert!(Runtime::new("localhost").is_ok());
    for refused in [
        "",
        "127.0.0.1:9001/x",
        "a b",
        "user@host",
        "host?x",
        "host#x",
        "h\u{f6}st",
    ] {
        assert_eq!(
            Runtime::new(refused),
            Err(RuntimeError::NotAnAddress),
            "{refused:?}"
        );
    }
}

#[test]
fn the_next_invocation_is_asked_for_and_read_within_the_most_an_event_holds() {
    let next = runtime().next();
    assert_eq!(next.method, Method::Get);
    assert_eq!(next.most, Some(MOST_EVENT_BYTES));
    assert_eq!(MOST_EVENT_BYTES, 6_291_456);
    assert_eq!(next.body, b"");
    assert_eq!(exposed(&next), Vec::<(String, String)>::new());
    assert_eq!(runtime().reading(1024).next().most, Some(1024));
}

#[test]
fn an_invocation_is_read_from_the_headers_and_the_body_lambda_answers_with() {
    let headers = [
        (
            "Lambda-Runtime-Aws-Request-Id",
            "8476a536-e9f4-11e8-9739-2dfe598c3fcd",
        ),
        ("Lambda-Runtime-Deadline-Ms", "1542409706888"),
        (
            "Lambda-Runtime-Invoked-Function-Arn",
            "arn:aws:lambda:us-east-2:123456789012:function:custom-runtime",
        ),
        (
            "Lambda-Runtime-Trace-Id",
            "Root=1-5bef4de7-ad49b0e87f6ef6c87fc2e700;Parent=9a9197af755a6419;Sampled=1",
        ),
    ];
    let Next::Invoked(invocation) = runtime().invoked(Ok(answered(200, &headers, r#"{"a":1}"#)))
    else {
        panic!("an invocation");
    };
    let context = invocation.context();
    assert_eq!(
        context.id().as_str(),
        "8476a536-e9f4-11e8-9739-2dfe598c3fcd"
    );
    assert_eq!(
        context.deadline().map(|at| at.to_string()).as_deref(),
        Some("2018-11-16T23:08:26.888Z")
    );
    assert_eq!(
        context.function_arn(),
        Some("arn:aws:lambda:us-east-2:123456789012:function:custom-runtime")
    );
    assert_eq!(
        context.trace_id(),
        Some("Root=1-5bef4de7-ad49b0e87f6ef6c87fc2e700;Parent=9a9197af755a6419;Sampled=1")
    );
    assert_eq!(invocation.event(), br#"{"a":1}"#);
}

#[test]
fn an_invocation_with_its_id_alone_is_read_with_nothing_else_said() {
    let headers = [("lambda-runtime-aws-request-id", "request-1")];
    assert_eq!(
        runtime().invoked(Ok(answered(200, &headers, ""))),
        Next::Invoked(Invocation::new(Context::new(id("request-1")), ""))
    );
}

#[test]
fn a_wait_that_timed_out_is_asked_again_and_any_other_failure_stops() {
    assert_eq!(
        runtime().invoked(unanswered(UnansweredKind::TimedOut)),
        Next::Again
    );
    for kind in [
        UnansweredKind::Unsendable,
        UnansweredKind::Refused,
        UnansweredKind::Unconnected,
        UnansweredKind::Broken,
    ] {
        let Err(error) = unanswered(kind) else {
            unreachable!()
        };
        assert_eq!(
            runtime().invoked(Err(error.clone())),
            Next::Stop(Stopped::Unreachable(error))
        );
    }
    for status in [403, 404, 500, 302] {
        assert_eq!(
            runtime().invoked(Ok(answered(status, &[], ""))),
            Next::Stop(Stopped::Refused(status))
        );
    }
}

#[test]
fn an_invocation_without_an_id_a_path_can_carry_stops_the_runtime() {
    for headers in [
        vec![],
        vec![("Lambda-Runtime-Aws-Request-Id", "")],
        vec![("Lambda-Runtime-Aws-Request-Id", "../../init/error")],
    ] {
        assert_eq!(
            runtime().invoked(Ok(answered(200, &headers, "{}"))),
            Next::Stop(Stopped::Unidentified)
        );
    }
}

#[test]
fn an_invocation_that_cannot_be_read_further_is_answered_with_why() {
    let deadline = |deadline: &str| {
        let headers = [
            ("Lambda-Runtime-Aws-Request-Id", "request-1"),
            ("Lambda-Runtime-Deadline-Ms", deadline),
        ];
        runtime().invoked(Ok(answered(200, &headers, "{}")))
    };
    let unreadable =
        Next::Unanswerable(id("request-1"), Failure::unreadable(RuntimeError::Deadline));
    for refused in [
        "",
        "-1",
        "+1",
        "1.5",
        "soon",
        "99999999999999999999",
        "9223372036854775807",
    ] {
        assert_eq!(deadline(refused), unreadable, "{refused:?}");
    }
    assert!(matches!(deadline("0"), Next::Invoked(_)));
    let headers = [("Lambda-Runtime-Aws-Request-Id", "request-1")];
    let long = "a".repeat(11);
    assert_eq!(
        runtime().reading(10).invoked(Ok(Response::new(
            200,
            Headers::received(headers),
            long.clone()
        )
        .within(10))),
        Next::Unanswerable(
            id("request-1"),
            Failure::unreadable(RuntimeError::TooLarge(TooLong::new(10)))
        )
    );
    // The limit that held is the client's, where it read less than asked.
    assert_eq!(
        runtime().reading(10).invoked(Ok(
            Response::new(200, Headers::received(headers), long).within(4)
        )),
        Next::Unanswerable(
            id("request-1"),
            Failure::unreadable(RuntimeError::TooLarge(TooLong::new(4)))
        )
    );
}

#[test]
fn an_answer_is_posted_to_its_invocation_and_sealed_where_it_holds_a_secret() {
    let plain = runtime().answer(&id("request-1"), &SecretText::plain(r#"{"ok":true}"#));
    assert_eq!(plain.method, Method::Post);
    assert_eq!(
        plain.url.expose().as_str(),
        "http://127.0.0.1:9001/2018-06-01/runtime/invocation/request-1/response"
    );
    assert_eq!(plain.body, br#"{"ok":true}"#);
    assert!(!plain.sealed);
    assert_eq!(exposed(&plain), Vec::<(String, String)>::new());
    let secret = SecretText::plain(r#"{"token":"#)
        .and_secret(lunarlight_secret::Secret::new(r#""hunter2""#.to_owned()))
        .and("}");
    let sealed = runtime().answer(&id("request-1"), &secret);
    assert_eq!(sealed.body, br#"{"token":"hunter2"}"#);
    assert!(sealed.sealed);
    assert!(!format!("{sealed:?}").contains("hunter2"));
}

#[test]
fn a_failure_is_posted_with_its_kind_in_a_header_where_one_can_carry_it() {
    let failure = Failure::new("Function.Refused", "no such user");
    let posted = runtime().failure(&id("request-1"), &failure);
    assert_eq!(posted.method, Method::Post);
    assert_eq!(
        posted.url.expose().as_str(),
        "http://127.0.0.1:9001/2018-06-01/runtime/invocation/request-1/error"
    );
    assert_eq!(
        exposed(&posted),
        [
            ("Content-Type".to_owned(), "application/json".to_owned()),
            (
                "Lambda-Runtime-Function-Error-Type".to_owned(),
                "Function.Refused".to_owned()
            ),
        ]
    );
    assert_eq!(posted.body, failure.written().into_bytes());
    let started = runtime().init_failure(&failure);
    assert_eq!(
        started.url.expose().as_str(),
        "http://127.0.0.1:9001/2018-06-01/runtime/init/error"
    );
    assert_eq!(exposed(&started), exposed(&posted));
    assert_eq!(started.body, posted.body);
    let unwritable = Failure::new("Function.Bad\nKind", "m");
    let posted = runtime().failure(&id("request-1"), &unwritable);
    assert_eq!(
        exposed(&posted),
        [("Content-Type".to_owned(), "application/json".to_owned())]
    );
    assert_eq!(posted.unsendable(), None);
    assert_eq!(posted.body, unwritable.written().into_bytes());
}

#[test]
fn what_is_said_to_an_answer_is_taken_refused_lost_or_a_reason_to_stop() {
    let given = |status: u16| Given::of(Ok(answered(status, &[], "")));
    assert_eq!(given(202), Ok(Given::Accepted));
    assert_eq!(given(200), Ok(Given::Accepted));
    for status in [400, 403, 413, 499] {
        assert_eq!(given(status), Ok(Given::Refused(status)));
    }
    for status in [500, 502, 599] {
        assert_eq!(given(status), Err(Stopped::Refused(status)));
    }
    let Err(error) = unanswered(UnansweredKind::Broken) else {
        unreachable!()
    };
    assert_eq!(Given::of(Err(error.clone())), Ok(Given::Lost(error)));
}
