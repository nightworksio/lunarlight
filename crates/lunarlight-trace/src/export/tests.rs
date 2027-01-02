use lunarlight_http::Headers;
use lunarlight_said::Says as _;
use lunarlight_secret::{Secret, SecretText};

use super::*;

/// A collector's answer of `status` with `body`.
fn answer(status: u16, body: &str) -> Response {
    Response::new(status, Headers::new(), body)
}

#[test]
fn a_success_takes_every_span_but_those_it_says_it_did_not() {
    assert_eq!(settled(Signal::Traces, 3, &Ok(answer(200, ""))), Ok(3));
    assert_eq!(
        settled(Signal::Traces, 3, &Ok(answer(202, "not json"))),
        Ok(3)
    );
    assert_eq!(
        settled(
            Signal::Traces,
            3,
            &Ok(answer(200, r#"{"partialSuccess":{}}"#))
        ),
        Ok(3)
    );
    let partly = r#"{"partialSuccess":{"rejectedSpans":"2","errorMessage":"too old"}}"#;
    assert_eq!(settled(Signal::Traces, 3, &Ok(answer(200, partly))), Ok(1));
    let past = r#"{"partialSuccess":{"rejectedSpans":9}}"#;
    assert_eq!(settled(Signal::Traces, 3, &Ok(answer(200, past))), Ok(0));
    let odd = r#"{"partialSuccess":{"rejectedSpans":"many"}}"#;
    assert_eq!(settled(Signal::Traces, 3, &Ok(answer(200, odd))), Ok(3));
    // Of two counts another reader may keep the other, so neither is read.
    let twice = r#"{"partialSuccess":{"rejectedSpans":1,"rejectedSpans":2}}"#;
    assert_eq!(settled(Signal::Traces, 3, &Ok(answer(200, twice))), Ok(3));
    let mut unreadable = answer(200, "");
    unreadable.body = Some(b"{\"partialSuccess\":{\"rejectedSpans\":1},\"a\":\"\xff\"}".to_vec());
    assert_eq!(settled(Signal::Traces, 3, &Ok(unreadable)), Ok(3));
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
    let points = ExportError::Unanswered {
        signal: Signal::Metrics,
        unanswered: UnansweredKind::Broken,
        records: 2,
    };
    assert_eq!(
        points.to_string(),
        "the collector did not answer (broken), and 2 data points were lost"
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
    assert_eq!(
        refused.said().json(),
        r#"{"id":"trace.export.refused","arguments":{"status":401,"lost":{"id":"trace.lost.logs","arguments":{"records":1}}}}"#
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
        r#"Endpoint { encoding: Json, host: "collector.example", .. }"#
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
fn an_endpoint_keeps_the_hosts_its_secrets_are_bound_to() {
    let bound = |value: &str, host: &str| -> Secret<String> {
        let secret: Secret<String> = Secret::named("COLLECTOR_KEY", value);
        secret.only_to([host]).unwrap()
    };
    let at = |host: &str| SecretText::secret(bound("https://collector.example:4317", host));
    for made in [
        Endpoint::json(at("other.example")),
        Endpoint::protobuf(at("other.example")),
        Endpoint::grpc(at("other.example"), Signal::Logs),
        Endpoint::json("https://collector.example/v1/logs")
            .header("authorization", bound("Bearer hunter2", "other.example")),
    ] {
        let refused = made.misdirected().unwrap();
        assert_eq!(refused.kind(), "unlisted", "{made:?}");
        assert_eq!(refused.host(), Some("collector.example"), "{made:?}");
        assert_eq!(refused.secret(), Some("COLLECTOR_KEY"), "{made:?}");
        let export = made.export(Signal::Logs, 1, b"{}".to_vec());
        assert_eq!(export.request().misdirected(), Some(refused));
    }
    let several = at("other.example").and_secret(bound("/v1/logs", "other.example"));
    let refused = Endpoint::json(several).misdirected().unwrap();
    assert_eq!(refused.secret(), None, "no one name is the right one");
    let key = bound("Bearer hunter2", "collector.example");
    let made = Endpoint::grpc(at("collector.example"), Signal::Logs).header("authorization", key);
    assert_eq!(made.misdirected(), None);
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
    assert_eq!(
        settled(Signal::Metrics, 3, &Ok(answer(200, metrics))),
        Ok(2)
    );
    let logs = r#"{"partialSuccess":{"rejectedLogRecords":3}}"#;
    assert_eq!(settled(Signal::Logs, 3, &Ok(answer(200, logs))), Ok(0));
    assert_eq!(settled(Signal::Traces, 3, &Ok(answer(200, logs))), Ok(3));
    assert_eq!(Signal::ALL.map(Signal::name), ["traces", "metrics", "logs"]);
    assert_eq!(
        Signal::ALL.map(Signal::records),
        ["spans", "data points", "log records"]
    );
}

/// An answer of `200` written as `media`, saying `headers` beside, of
/// `body`.
fn written(media: &str, headers: &[(&str, &str)], body: &[u8]) -> Response {
    let mut said = Headers::new();
    said.add("content-type", SecretText::plain(media));
    for (name, value) in headers {
        said.add(*name, SecretText::plain(*value));
    }
    Response::new(200, said, body.to_vec())
}

#[test]
fn an_answer_is_read_in_the_encoding_it_says_it_is_written_in() {
    // `partial_success { rejected_… 2 }`, in protobuf.
    let partial = [0x0a, 0x02, 0x08, 0x02];
    let protobuf = written(PROTOBUF, &[], &partial);
    assert_eq!(settled(Signal::Logs, 5, &Ok(protobuf)), Ok(3));
    let framed = written(
        "application/grpc+proto",
        &[("grpc-status", "0")],
        &grpc::framed(&partial),
    );
    assert_eq!(settled(Signal::Metrics, 5, &Ok(framed)), Ok(3));
    let unframed = written(GRPC, &[("grpc-status", "0")], &partial);
    assert_eq!(settled(Signal::Metrics, 5, &Ok(unframed)), Ok(5));
    let json = written(JSON, &[], br#"{"partialSuccess":{"rejectedSpans":"1"}}"#);
    assert_eq!(settled(Signal::Traces, 5, &Ok(json)), Ok(4));
}

#[test]
fn a_grpc_status_other_than_ok_fails_the_export_and_says_whether_to_wait() {
    for (status, may_pass) in [("14", true), ("3", false), ("x", false)] {
        let answer = written(
            GRPC,
            &[("grpc-status", status), ("grpc-message", "hunter2")],
            b"",
        );
        let failed = settled(Signal::Traces, 2, &Ok(answer)).unwrap_err();
        assert_eq!(failed.kind(), "failed");
        assert_eq!(failed.records(), 2);
        assert_eq!(failed.signal(), Signal::Traces);
        assert_eq!(failed.may_pass(), may_pass, "{status}");
        assert!(!failed.to_string().contains("hunter2"));
    }
    // An answer of gRPC with no status at all is one of an unknown error.
    let silent = written(GRPC, &[], b"");
    let failed = settled(Signal::Traces, 1, &Ok(silent)).unwrap_err();
    assert_eq!(
        failed.to_string(),
        "the collector answered with gRPC status 2, and 1 spans were lost"
    );
    for status in 0..20 {
        let failed = ExportError::Failed {
            signal: Signal::Logs,
            status,
            records: 1,
        };
        assert_eq!(failed.may_pass(), grpc::RETRYABLE.contains(&status));
    }
}

#[test]
fn each_encoding_writes_its_request_as_it_is_sent() {
    let json = Endpoint::json("https://collector.example/v1/traces");
    let protobuf = Endpoint::protobuf("https://collector.example/v1/traces");
    let over_grpc = Endpoint::grpc("https://collector.example:4317", Signal::Logs);
    assert_eq!(
        [&json, &protobuf, &over_grpc].map(Endpoint::encoding),
        Encoding::ALL
    );
    assert_eq!(
        Encoding::ALL.map(Encoding::name),
        ["json", "protobuf", "grpc"]
    );
    let media = |endpoint: &Endpoint| {
        let export = endpoint.export(Signal::Logs, 1, b"ab".to_vec());
        let request = export.into_request();
        let said = |name: &str| {
            request
                .headers
                .get(name)
                .map(|value| value.expose().to_string())
        };
        (
            said("content-type"),
            said("te"),
            request.body.clone(),
            request.url.expose().to_string(),
        )
    };
    assert_eq!(
        media(&json),
        (
            Some(JSON.to_owned()),
            None,
            b"ab".to_vec(),
            "https://collector.example/v1/traces".to_owned()
        )
    );
    assert_eq!(media(&protobuf).0.as_deref(), Some(PROTOBUF));
    assert_eq!(
        media(&over_grpc),
        (
            Some(GRPC.to_owned()),
            Some("trailers".to_owned()),
            grpc::framed(b"ab"),
            "https://collector.example:4317/opentelemetry.proto.collector.logs.v1.LogsService/Export".to_owned()
        )
    );
    assert_eq!(over_grpc.host(), "collector.example");
}
