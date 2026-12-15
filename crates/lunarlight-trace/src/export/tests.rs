use lunarlight_http::Headers;
use lunarlight_secret::{Secret, SecretText};

use super::*;

/// A collector's answer of `status` with `body`.
fn answer(status: u16, body: &str) -> Response {
    Response::new(status, Headers::new(), body)
}

#[test]
fn a_success_takes_every_span_but_those_it_says_it_did_not() {
    assert_eq!(settled(Signal::Traces, 3, &Ok(answer(200, ""))), Ok(3));
    assert_eq!(settled(Signal::Traces, 3, &Ok(answer(202, "not json"))), Ok(3));
    assert_eq!(
        settled(Signal::Traces, 3, &Ok(answer(200, r#"{"partialSuccess":{}}"#))),
        Ok(3)
    );
    let partly = r#"{"partialSuccess":{"rejectedSpans":"2","errorMessage":"too old"}}"#;
    assert_eq!(settled(Signal::Traces, 3, &Ok(answer(200, partly))), Ok(1));
    let past = r#"{"partialSuccess":{"rejectedSpans":9}}"#;
    assert_eq!(settled(Signal::Traces, 3, &Ok(answer(200, past))), Ok(0));
    let odd = r#"{"partialSuccess":{"rejectedSpans":"many"}}"#;
    assert_eq!(settled(Signal::Traces, 3, &Ok(answer(200, odd))), Ok(3));
    let mut unread = answer(200, "");
    unread.body = None;
    assert_eq!(settled(Signal::Traces, 3, &Ok(unread)), Ok(3));
}

#[test]
fn a_collector_that_refused_or_did_not_answer_is_an_error() {
    assert_eq!(
        settled(Signal::Traces, 2, &Ok(answer(503, ""))),
        Err(ExportError::Refused {
            signal: Signal::Traces,
            status: 503,
            records: 2
        })
    );
    let unanswered = HttpError::new(
        UnansweredKind::Broken,
        &SecretText::plain("https://c.example"),
        "",
    );
    assert_eq!(
        settled(Signal::Traces, 2, &Err(unanswered)),
        Err(ExportError::Unanswered {
            signal: Signal::Traces,
            unanswered: UnansweredKind::Broken,
            records: 2
        })
    );
}

#[test]
fn an_export_error_says_whether_the_next_may_fare_better() {
    let passing = [
        UnansweredKind::Unconnected,
        UnansweredKind::Broken,
        UnansweredKind::TimedOut,
    ];
    for unanswered in UnansweredKind::ALL {
        let error = ExportError::Unanswered {
            signal: Signal::Logs,
            unanswered,
            records: 4,
        };
        assert_eq!(error.may_pass(), passing.contains(&unanswered));
        assert_eq!(error.kind(), "unanswered");
        assert_eq!((error.signal(), error.records()), (Signal::Logs, 4));
    }
    for status in [400, 401, 429, 500, 502, 503, 504] {
        let error = ExportError::Refused {
            signal: Signal::Metrics,
            status,
            records: 1,
        };
        assert_eq!(error.may_pass(), matches!(status, 429 | 502 | 503 | 504));
        assert_eq!(error.kind(), "refused");
        assert_eq!((error.signal(), error.records()), (Signal::Metrics, 1));
    }
    let away = ExportError::Unanswered {
        signal: Signal::Traces,
        unanswered: UnansweredKind::TimedOut,
        records: 4,
    };
    assert_eq!(
        away.to_string(),
        "the collector did not answer (timed_out), and 4 spans were lost"
    );
    let refused = ExportError::Refused {
        signal: Signal::Logs,
        status: 401,
        records: 1,
    };
    assert_eq!(
        refused.to_string(),
        "the collector answered 401, and 1 log records were lost"
    );
}

#[test]
fn counts_add_up_what_came_of_each_export() {
    let mut counts = Counts::default();
    counts.settle(3, &Ok(2));
    counts.settle(
        2,
        &Err(ExportError::Refused {
            signal: Signal::Traces,
            status: 500,
            records: 2,
        }),
    );
    assert_eq!((counts.sent, counts.rejected, counts.failed), (2, 1, 2));
}

#[test]
fn an_endpoint_and_its_export_show_the_host_alone_and_no_part_of_a_token() {
    let token = "hunter2";
    let endpoint = Endpoint::json(format!(
        "https://user:{token}@collector.example:4318/v1/traces?key={token}"
    ))
    .header("authorization", Secret::new(format!("Bearer {token}")));
    assert_eq!(endpoint.host(), "collector.example");
    assert_eq!(
        format!("{endpoint:?}"),
        r#"Endpoint { host: "collector.example", .. }"#
    );
    let export = endpoint.export(Signal::Traces, 1, b"{}".to_vec());
    let shown = format!("{export:?}");
    assert_eq!(
        shown,
        r#"Export { signal: Traces, records: 1, host: "collector.example", .. }"#
    );
    assert!(!format!("{:?}", export.request()).contains(token));
    assert!(!export.request().to_string().contains(token));
    // The whole address is held as a secret, a plain one handed over too.
    assert!(export.request().url.holds_secret());
    assert_eq!(
        export.request().url.expose().as_str(),
        format!("https://user:{token}@collector.example:4318/v1/traces?key={token}")
    );
}

#[test]
fn a_host_is_read_from_any_address() {
    for (url, host) in [
        ("https://collector.example/v1/traces", "collector.example"),
        ("http://[::1]:4318/v1/traces", "[::1]"),
        ("http://10.0.0.1?key=x", "10.0.0.1"),
        ("collector.example#x", "collector.example"),
        ("", ""),
    ] {
        assert_eq!(Endpoint::json(SecretText::plain(url)).host(), host, "{url}");
    }
}

#[test]
fn a_partial_success_is_read_by_the_count_of_its_signal() {
    let metrics = r#"{"partialSuccess":{"rejectedDataPoints":"1","rejectedSpans":"3"}}"#;
    assert_eq!(settled(Signal::Metrics, 3, &Ok(answer(200, metrics))), Ok(2));
    let logs = r#"{"partialSuccess":{"rejectedLogRecords":3}}"#;
    assert_eq!(settled(Signal::Logs, 3, &Ok(answer(200, logs))), Ok(0));
    assert_eq!(settled(Signal::Traces, 3, &Ok(answer(200, logs))), Ok(3));
    assert_eq!(Signal::ALL.map(Signal::name), ["traces", "metrics", "logs"]);
    assert_eq!(
        Signal::ALL.map(Signal::records),
        ["spans", "data points", "log records"]
    );
}
