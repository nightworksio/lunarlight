use lunarlight_testkit::exchange::response;

use super::*;

fn kind(code: u16, headers: &[(&str, &str)], body: &str) -> Kind {
    refused(&response(code, headers, body), &Limits::default()).reason()
}

/// A refusal: its status, its headers, its body, and the kind it is read as.
type Case = (
    u16,
    &'static [(&'static str, &'static str)],
    &'static str,
    Kind,
);

/// A refusal of each provider, as its documentation writes one.
const CASES: [Case; 27] = [
    (
        429,
        &[],
        r#"{"type":"error","error":{"type":"rate_limit_error","message":"slow"}}"#,
        Kind::RateLimited,
    ),
    (
        429,
        &[],
        r#"{"type":"error","error":{"type":"rate_limit_error","message":"cap","details":{"error_code":"enforced_spend_limit_reached"}}}"#,
        Kind::Quota,
    ),
    (
        529,
        &[],
        r#"{"type":"error","error":{"type":"overloaded_error","message":"Overloaded"}}"#,
        Kind::Overloaded,
    ),
    (
        400,
        &[],
        r#"{"type":"error","error":{"type":"invalid_request_error","message":"prompt is too long: 210000 tokens > 200000 maximum"}}"#,
        Kind::ContextTooLong,
    ),
    (
        400,
        &[],
        r#"{"type":"error","error":{"type":"invalid_request_error","message":"model: unknown"}}"#,
        Kind::Rejected,
    ),
    (
        401,
        &[],
        r#"{"type":"error","error":{"type":"authentication_error","message":"invalid x-api-key"}}"#,
        Kind::Unauthorized,
    ),
    (
        402,
        &[],
        r#"{"type":"error","error":{"type":"billing_error","message":"pay"}}"#,
        Kind::Quota,
    ),
    (
        500,
        &[],
        r#"{"type":"error","error":{"type":"api_error","message":"oops"}}"#,
        Kind::ServerError,
    ),
    (
        429,
        &[],
        r#"{"error":{"message":"You exceeded your current quota","type":"insufficient_quota","code":"insufficient_quota"}}"#,
        Kind::Quota,
    ),
    (
        503,
        &[],
        r#"{"error":{"message":"busy","type":"service_unavailable_error","code":"server_is_overloaded"}}"#,
        Kind::Overloaded,
    ),
    (
        400,
        &[],
        r#"{"error":{"message":"too long","type":"invalid_request_error","code":"context_length_exceeded"}}"#,
        Kind::ContextTooLong,
    ),
    (
        400,
        &[],
        r#"{"error":{"message":"This model's maximum context length is 8192 tokens.","type":"BadRequestError","code":400}}"#,
        Kind::ContextTooLong,
    ),
    (
        400,
        &[],
        r#"{"error":{"code":400,"message":"API key not valid.","status":"INVALID_ARGUMENT","details":[{"@type":"type.googleapis.com/google.rpc.ErrorInfo","reason":"API_KEY_INVALID"}]}}"#,
        Kind::Unauthorized,
    ),
    (
        400,
        &[],
        r#"{"error":{"code":400,"message":"The input token count (1200000) exceeds the maximum number of tokens allowed (1048576).","status":"INVALID_ARGUMENT"}}"#,
        Kind::ContextTooLong,
    ),
    (
        429,
        &[],
        r#"{"error":{"code":429,"message":"quota","status":"RESOURCE_EXHAUSTED"}}"#,
        Kind::RateLimited,
    ),
    (
        503,
        &[],
        r#"{"error":{"code":503,"message":"overloaded","status":"UNAVAILABLE"}}"#,
        Kind::Overloaded,
    ),
    // Each meaning Google's words have, told by a word alone where the
    // status says no more than that the request was refused.
    (
        400,
        &[],
        r#"{"error":{"code":400,"status":"FAILED_PRECONDITION","details":[{"reason":"BILLING_DISABLED"}]}}"#,
        Kind::Quota,
    ),
    (
        400,
        &[],
        r#"{"error":{"code":400,"status":"PERMISSION_DENIED"}}"#,
        Kind::Unauthorized,
    ),
    (
        400,
        &[],
        r#"{"error":{"code":400,"status":"UNAVAILABLE"}}"#,
        Kind::Overloaded,
    ),
    (
        400,
        &[],
        r#"{"error":{"code":400,"details":[{"reason":"RATE_LIMIT_EXCEEDED"}]}}"#,
        Kind::RateLimited,
    ),
    (
        400,
        &[],
        r#"{"error":{"code":400,"status":"DEADLINE_EXCEEDED"}}"#,
        Kind::ServerError,
    ),
    (
        429,
        &[(
            "x-amzn-ErrorType",
            "ThrottlingException:http://internal.amazon.com/coral/com.amazon.bedrock/",
        )],
        r#"{"message":"Too many requests"}"#,
        Kind::RateLimited,
    ),
    (
        429,
        &[("x-amzn-ErrorType", "ModelNotReadyException")],
        r#"{"message":"not ready"}"#,
        Kind::Overloaded,
    ),
    (
        403,
        &[("x-amzn-ErrorType", "AccessDeniedException")],
        r#"{"Message":"denied"}"#,
        Kind::Unauthorized,
    ),
    (
        400,
        &[("x-amzn-ErrorType", "ValidationException")],
        r#"{"message":"Input is too long for requested model."}"#,
        Kind::ContextTooLong,
    ),
    (
        424,
        &[("x-amzn-ErrorType", "ModelErrorException")],
        r#"{"message":"failed"}"#,
        Kind::ServerError,
    ),
    (502, &[], "<html>Bad gateway</html>", Kind::ServerError),
];

#[test]
fn bedrock_s_error_is_named_as_aws_names_one() {
    // A throttled name in the body alone, after its namespace, with a status
    // that says the request is wrong.
    let typed = r#"{"__type":"com.amazon.bedrock#ThrottlingException","message":"slow"}"#;
    assert_eq!(kind(400, &[], typed), Kind::RateLimited);
    for name in lunarlight_aws::protocol::THROTTLED {
        assert_eq!(
            kind(400, &[("x-amzn-ErrorType", name)], "{}"),
            Kind::RateLimited,
            "{name}"
        );
    }
    // A header that names nothing kept is no word, and the body's name is
    // not read in its place.
    let header = [("x-amzn-ErrorType", "Throttling Exception")];
    let throttled = r#"{"__type":"ThrottlingException"}"#;
    assert_eq!(kind(400, &header, throttled), Kind::Rejected);
    let header = [("x-amzn-ErrorType", "a#AccessDeniedException:x")];
    assert_eq!(kind(400, &header, "{}"), Kind::Unauthorized);
}

#[test]
fn each_provider_s_words_tell_the_kind_before_its_status() {
    for (code, headers, body, expected) in CASES {
        assert_eq!(kind(code, headers, body), expected, "{code} {body}");
    }
    assert_eq!(kind(413, &[], ""), Kind::ContextTooLong);
    assert_eq!(
        kind(404, &[], r#"{"error":"model 'x' not found"}"#),
        Kind::Rejected
    );
    assert_eq!(kind(408, &[], ""), Kind::ServerError);
}

#[test]
fn a_status_no_word_tells_is_read_as_every_client_reads_it() {
    // A 403 that asks for a wait is a rate limit, and one that does not a
    // key refused.
    assert_eq!(kind(403, &[("retry-after", "20")], ""), Kind::RateLimited);
    assert_eq!(kind(403, &[], ""), Kind::Unauthorized);
    assert_eq!(kind(402, &[], ""), Kind::Quota);
    assert_eq!(kind(529, &[], ""), Kind::Overloaded);
    assert_eq!(kind(424, &[], ""), Kind::ServerError);
    // No try cures a 501, and a redirection that was not followed is the
    // caller's to change.
    assert_eq!(kind(501, &[], ""), Kind::Rejected);
    assert_eq!(kind(302, &[], ""), Kind::Rejected);
}

#[test]
fn a_wait_is_read_from_the_headers_or_from_gemini_s_retry_info() {
    let limits = Limits::default();
    let waited = |headers: &[(&str, &str)], body: &str| {
        refused(&response(429, headers, body), &limits).retry_after()
    };
    assert_eq!(
        waited(&[("retry-after", "30")], "{}"),
        Some(Duration::from_secs(30))
    );
    let gemini = r#"{"error":{"code":429,"status":"RESOURCE_EXHAUSTED","message":"q","details":[{"@type":"type.googleapis.com/google.rpc.RetryInfo","retryDelay":"1.5s"}]}}"#;
    assert_eq!(waited(&[], gemini), Some(Duration::from_millis(1500)));
    // The delay is the first RetryInfo's: a detail of another kind says none.
    let details = r#"{"error":{"code":429,"status":"RESOURCE_EXHAUSTED","details":[{"@type":"type.googleapis.com/google.rpc.ErrorInfo","retryDelay":"9s"},{"@type":"type.googleapis.com/google.rpc.RetryInfo","retryDelay":"2s"},{"@type":"type.googleapis.com/google.rpc.RetryInfo","retryDelay":"7s"}]}}"#;
    assert_eq!(waited(&[], details), Some(Duration::from_secs(2)));
    assert_eq!(waited(&[], "{}"), None);
    let overloaded = refused(&response(529, &[("retry-after", "4")], ""), &limits);
    assert_eq!(overloaded.retry_after(), Some(Duration::from_secs(4)));
    let rejected = refused(&response(400, &[("retry-after", "4")], ""), &limits);
    assert_eq!(rejected.retry_after(), None);
}

#[test]
fn a_delay_is_read_as_protobuf_writes_a_duration() {
    assert_eq!(delay("34s"), Some(Duration::from_secs(34)));
    assert_eq!(delay("0.000000001s"), Some(Duration::new(0, 1)));
    for written in [
        "34",
        "s",
        ".5s",
        "1.s5",
        "-1s",
        "+5s",
        "1.+5s",
        "1.0000000001s",
        "1e3s",
    ] {
        assert_eq!(delay(written), None, "{written}");
    }
}

#[test]
fn what_the_provider_said_is_kept_short_and_withheld() {
    let limits = Limits::default().excerpt(40);
    let said = |body: &str| {
        refused(&response(400, &[], body), &limits)
            .said()
            .map(ToString::to_string)
    };
    assert_eq!(
        said(r#"{"error":{"message":"model: unknown"}}"#).as_deref(),
        Some("model: unknown")
    );
    assert_eq!(said(r#"{"message":"bad"}"#).as_deref(), Some("bad"));
    assert_eq!(said("plain words").as_deref(), Some("plain words"));
    assert_eq!(said(r#"{"other":1}"#), None);
    let leaked = said(r#"{"error":{"message":"bad key password=hunter2"}}"#).unwrap();
    assert!(!leaked.contains("hunter2"), "{leaked}");
    let cut = refused(&response(500, &[], "x").within(0), &limits);
    assert_eq!((cut.reason(), cut.said()), (Kind::ServerError, None));
    assert_eq!(cut.status(), Some(500));
}

#[test]
fn typesafe_s_detail_is_told_as_a_sentence_an_object_or_a_list() {
    let limits = Limits::default();
    let said = |body: &str| {
        refused(&response(400, &[], body), &limits)
            .said()
            .map(ToString::to_string)
    };
    assert_eq!(
        said(r#"{"detail":"Bad body."}"#).as_deref(),
        Some("Bad body.")
    );
    assert_eq!(
        said(r#"{"detail":{"message":"Too long.","type":"x"}}"#).as_deref(),
        Some("Too long.")
    );
    assert_eq!(
        said(r#"{"detail":[{"loc":["body"],"msg":"Field required","type":"missing"},{"msg":"Other"}]}"#)
            .as_deref(),
        Some("Field required")
    );
    assert_eq!(said(r#"{"detail":[]}"#), None);
    assert_eq!(said(r#"{"detail":{"type":"x"}}"#), None);
    for body in [
        r#"{"detail":{"type":"max_tokens_exceeded"}}"#,
        r#"{"detail":{"code":"max_tokens_exceeded"}}"#,
        r#"{"detail":[{"msg":"long","type":"max_tokens_exceeded"}]}"#,
        r#"{"detail":"max_tokens_exceeded"}"#,
    ] {
        assert_eq!(kind(400, &[], body), Kind::ContextTooLong, "{body}");
    }
    assert_eq!(
        kind(400, &[], r#"{"detail":{"type":"missing"}}"#),
        Kind::Rejected
    );
}
