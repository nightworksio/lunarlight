use std::time::Duration;

use lunarlight_http::{Headers, Response};

use super::*;

fn api(provider: Provider) -> Api {
    match provider {
        Provider::Postmark => Api::postmark(key()).unwrap(),
        Provider::Resend => Api::resend(key()).unwrap(),
        Provider::Mailgun => Api::mailgun("mg.example.org", &key()).unwrap(),
        Provider::Graph => Api::graph_me(key()).unwrap(),
        Provider::Gmail => Api::gmail_me(key()).unwrap(),
        Provider::Ses => Api::ses("https://email.us-east-1.amazonaws.com").unwrap(),
    }
}

fn answer(status: u16, headers: &[(&str, &str)], body: &str) -> Response {
    let headers = Headers::received(headers.iter().copied());
    Response::new(status, headers, body.as_bytes().to_vec())
}

fn json(status: u16, body: &str) -> Response {
    answer(status, &[("Content-Type", "application/json")], body)
}

/// What `provider` reads `response` as: the id it sent, or the kind, the
/// code and the wait of its refusal.
fn read(
    provider: Provider,
    response: &Response,
) -> Result<Option<String>, (Kind, Option<String>, Option<Duration>)> {
    api(provider)
        .read(response)
        .map(|sent| {
            assert_eq!(sent.provider(), provider);
            sent.id().map(str::to_owned)
        })
        .map_err(|error| {
            assert_eq!(
                (error.provider(), error.status()),
                (provider, Some(response.status))
            );
            (
                error.reason(),
                error.code().map(str::to_owned),
                error.retry_after(),
            )
        })
}

fn refusal(
    kind: Kind,
    code: Option<&str>,
) -> Result<Option<String>, (Kind, Option<String>, Option<Duration>)> {
    Err((kind, code.map(str::to_owned), None))
}

#[test]
fn each_provider_s_success_names_its_id_as_its_documentation_shows_it() {
    let postmark = json(
        200,
        r#"{"To":"receiver@example.com","SubmittedAt":"2014-02-17T07:25:01.4178645-05:00","MessageID":"0a129aee-e1cd-480d-b08d-4f48548ff48d","ErrorCode":0,"Message":"OK"}"#,
    );
    assert_eq!(
        read(Provider::Postmark, &postmark),
        Ok(Some("0a129aee-e1cd-480d-b08d-4f48548ff48d".to_owned()))
    );
    let resend = json(200, r#"{"id":"49a3999c-0ce1-4ea6-ab68-afcd6dc2e794"}"#);
    assert_eq!(
        read(Provider::Resend, &resend),
        Ok(Some("49a3999c-0ce1-4ea6-ab68-afcd6dc2e794".to_owned()))
    );
    let mailgun = json(
        200,
        r#"{"id":"<20111114174239.25659.5817@samples.mailgun.org>","message":"Queued. Thank you."}"#,
    );
    assert_eq!(
        read(Provider::Mailgun, &mailgun),
        Ok(Some(
            "<20111114174239.25659.5817@samples.mailgun.org>".to_owned()
        ))
    );
    let ses = json(200, r#"{"MessageId":"0100018c-example-000000"}"#);
    assert_eq!(
        read(Provider::Ses, &ses),
        Ok(Some("0100018c-example-000000".to_owned()))
    );
    let gmail = json(
        200,
        r#"{"id":"18c2f1e0a1b2c3d4","threadId":"18c2f1e0a1b2c3d4","labelIds":["SENT"]}"#,
    );
    assert_eq!(
        read(Provider::Gmail, &gmail),
        Ok(Some("18c2f1e0a1b2c3d4".to_owned()))
    );
    assert_eq!(read(Provider::Graph, &answer(202, &[], "")), Ok(None));
    assert_eq!(read(Provider::Graph, &json(202, r#"{"id":"x"}"#)), Ok(None));
}

#[test]
fn a_success_whose_id_cannot_be_kept_is_sent_all_the_same_without_it() {
    let long = format!(r#"{{"id":"{}"}}"#, "i".repeat(MOST_ID));
    assert_eq!(
        read(Provider::Resend, &json(200, &long)),
        Ok(Some("i".repeat(MOST_ID)))
    );
    for body in [
        format!(r#"{{"id":"{}"}}"#, "i".repeat(MOST_ID + 1)),
        r#"{"id":""}"#.to_owned(),
        r#"{"id":"a b"}"#.to_owned(),
        r#"{"id":"é"}"#.to_owned(),
        r#"{"id":7}"#.to_owned(),
        r#"{"id":"a","id":"b"}"#.to_owned(),
        r#"["id"]"#.to_owned(),
        "not json".to_owned(),
        String::new(),
    ] {
        assert_eq!(
            read(Provider::Resend, &json(200, &body)),
            Ok(None),
            "{body}"
        );
    }
    let mut cut = json(200, r#"{"id":"x"}"#);
    cut.body = None;
    assert_eq!(read(Provider::Resend, &cut), Ok(None));
    let large = format!(r#"{{"id":"x","pad":"{}"}}"#, " ".repeat(MOST_ANSWER_BYTES));
    assert_eq!(read(Provider::Resend, &json(200, &large)), Ok(None));
}

#[test]
fn postmark_names_an_inactive_recipient_and_a_token_by_its_error_code() {
    let coded = |status, code: u32| {
        json(
            status,
            &format!(r#"{{"ErrorCode":{code},"Message":"Something about it."}}"#),
        )
    };
    for (status, code, kind) in [
        (422, 406, Kind::RejectedRecipient),
        (401, 10, Kind::AuthFailed),
        (422, 10, Kind::AuthFailed),
        (422, 1480, Kind::AuthFailed),
        (422, 300, Kind::Refused),
        (422, 412, Kind::Refused),
        (500, 101, Kind::ProviderDown),
        (503, 100, Kind::ProviderDown),
    ] {
        let code = code.to_string();
        assert_eq!(
            read(Provider::Postmark, &coded(status, code.parse().unwrap())),
            refusal(kind, Some(&code))
        );
    }
    assert_eq!(
        read(Provider::Postmark, &json(422, r#"{"ErrorCode":"406"}"#)),
        refusal(Kind::Refused, None)
    );
    assert_eq!(
        read(Provider::Postmark, &json(422, r#"{"ErrorCode":1e3}"#)),
        refusal(Kind::Refused, None)
    );
}

#[test]
fn resend_names_its_refusal_by_its_name() {
    let named = |status, name: &str| {
        json(
            status,
            &format!(r#"{{"statusCode":{status},"name":"{name}","message":"It says why."}}"#),
        )
    };
    for (status, name, kind) in [
        (401, "missing_api_key", Kind::AuthFailed),
        (403, "invalid_api_key", Kind::AuthFailed),
        (401, "validation_error", Kind::AuthFailed),
        (403, "validation_error", Kind::Refused),
        (422, "validation_error", Kind::Refused),
        (422, "invalid_attachment", Kind::Refused),
        (409, "concurrent_idempotent_requests", Kind::Transient),
        (409, "invalid_idempotent_request", Kind::Refused),
        (429, "rate_limit_exceeded", Kind::RateLimited),
        (429, "daily_quota_exceeded", Kind::RateLimited),
        (500, "application_error", Kind::ProviderDown),
    ] {
        assert_eq!(
            read(Provider::Resend, &named(status, name)),
            refusal(kind, Some(name))
        );
    }
}

#[test]
fn graph_names_its_refusal_by_its_error_s_code() {
    let coded = |status, code: &str| {
        json(
            status,
            &format!(r#"{{"error":{{"code":"{code}","message":"It says why."}}}}"#),
        )
    };
    for (status, code, kind) in [
        (400, "ErrorInvalidRecipients", Kind::RejectedRecipient),
        (400, "ErrorMessageSizeExceeded", Kind::TooLarge),
        (400, "ErrorMimeContentInvalidBase64String", Kind::Refused),
        (401, "InvalidAuthenticationToken", Kind::AuthFailed),
        (403, "ErrorAccessDenied", Kind::AuthFailed),
        (404, "ErrorInvalidUser", Kind::Refused),
        (503, "serviceNotAvailable", Kind::ProviderDown),
    ] {
        assert_eq!(
            read(Provider::Graph, &coded(status, code)),
            refusal(kind, Some(code))
        );
    }
}

/// Gmail's refusals as its guide to its errors writes each
/// (<https://developers.google.com/workspace/gmail/api/guides/handle-errors>).
#[test]
fn gmail_names_its_refusal_by_the_reason_of_its_first_error() {
    let reasoned = |status, reason: &str| {
        json(
            status,
            &format!(
                r#"{{"error":{{"errors":[{{"domain":"global","reason":"{reason}","message":"It says why."}},{{"reason":"other"}}],"code":{status},"message":"It says why."}}}}"#
            ),
        )
    };
    for (status, reason, kind) in [
        (400, "badRequest", Kind::Refused),
        (401, "authError", Kind::AuthFailed),
        (403, "dailyLimitExceeded", Kind::Refused),
        (403, "PERMISSION_DENIED", Kind::AuthFailed),
        (400, "keyInvalid", Kind::AuthFailed),
        (400, "UNAVAILABLE", Kind::ProviderDown),
        (400, "backendError", Kind::ProviderDown),
        (403, "domainPolicy", Kind::AuthFailed),
        (403, "rateLimitExceeded", Kind::RateLimited),
        (403, "userRateLimitExceeded", Kind::RateLimited),
        (429, "rateLimitExceeded", Kind::RateLimited),
        (500, "backendError", Kind::ProviderDown),
    ] {
        assert_eq!(
            read(Provider::Gmail, &reasoned(status, reason)),
            refusal(kind, Some(reason))
        );
    }
    // Another provider's code is no reason of Gmail's, and Gmail's is no
    // code of another's.
    assert_eq!(
        read(Provider::Graph, &reasoned(403, "rateLimitExceeded")),
        refusal(Kind::AuthFailed, None)
    );
    assert_eq!(
        read(
            Provider::Gmail,
            &json(403, r#"{"error":{"code":"rateLimitExceeded"}}"#)
        ),
        refusal(Kind::AuthFailed, None)
    );
    for body in [
        r#"{"error":{"errors":[]}}"#,
        r#"{"error":{"errors":{"reason":"rateLimitExceeded"}}}"#,
        r#"{"error":{"errors":[{"reason":7}]}}"#,
        r#"{"error":{"errors":["rateLimitExceeded"]}}"#,
        r#"{"errors":[{"reason":"rateLimitExceeded"}]}"#,
    ] {
        assert_eq!(
            read(Provider::Gmail, &json(403, body)),
            refusal(Kind::AuthFailed, None),
            "{body}"
        );
    }
    let limited = answer(429, &[("Retry-After", "9")], "");
    assert_eq!(
        read(Provider::Gmail, &limited),
        Err((Kind::RateLimited, None, Some(Duration::from_secs(9))))
    );
}

#[test]
fn ses_names_its_refusal_by_its_error_type_cut_to_its_name() {
    for (status, header, body, code, kind) in [
        (
            400,
            Some("MessageRejected:http://internal.amazon.com/"),
            "{}",
            "MessageRejected",
            Kind::Refused,
        ),
        (
            400,
            None,
            r#"{"__type":"com.amazonaws.ses#ThrottlingException","message":"Slow down"}"#,
            "ThrottlingException",
            Kind::RateLimited,
        ),
        (
            429,
            None,
            r#"{"code":"TooManyRequestsException"}"#,
            "TooManyRequestsException",
            Kind::RateLimited,
        ),
        (
            400,
            None,
            r#"{"__type":"AccountSuspendedException"}"#,
            "AccountSuspendedException",
            Kind::Refused,
        ),
        (
            400,
            None,
            r#"{"__type":"UnrecognizedClientException"}"#,
            "UnrecognizedClientException",
            Kind::AuthFailed,
        ),
        (
            403,
            Some("SignatureDoesNotMatch"),
            "{}",
            "SignatureDoesNotMatch",
            Kind::AuthFailed,
        ),
        (
            403,
            Some("AccessDeniedException"),
            "Forbidden",
            "AccessDeniedException",
            Kind::AuthFailed,
        ),
        (
            400,
            None,
            r#"{"__type":"ExpiredTokenException"}"#,
            "ExpiredTokenException",
            Kind::AuthFailed,
        ),
        (
            413,
            None,
            r#"{"__type":"RequestEntityTooLargeException"}"#,
            "RequestEntityTooLargeException",
            Kind::TooLarge,
        ),
        (
            400,
            None,
            r#"{"__type":"RequestEntityTooLargeException"}"#,
            "RequestEntityTooLargeException",
            Kind::Refused,
        ),
        (
            500,
            None,
            r#"{"__type":"InternalFailure"}"#,
            "InternalFailure",
            Kind::ProviderDown,
        ),
    ] {
        let mut headers = vec![("Content-Type", "application/json")];
        headers.extend(header.map(|value| ("X-Amzn-ErrorType", value)));
        assert_eq!(
            read(Provider::Ses, &answer(status, &headers, body)),
            refusal(kind, Some(code)),
            "{body}"
        );
    }
}

#[test]
fn ses_keeps_a_name_as_aws_keeps_one_and_any_of_its_throttled_names_is_a_rate_limit() {
    for name in lunarlight_aws::protocol::THROTTLED {
        let body = format!(r#"{{"__type":"{name}"}}"#);
        assert_eq!(
            read(Provider::Ses, &json(400, &body)),
            refusal(Kind::RateLimited, Some(name)),
            "{name}"
        );
    }
    for body in [
        r#"{"__type":"Under_score"}"#,
        r#"{"__type":"aws#"}"#,
        r#"{"code":"a token"}"#,
    ] {
        assert_eq!(
            read(Provider::Ses, &json(400, body)),
            refusal(Kind::Refused, None),
            "{body}"
        );
    }
    let headed = answer(
        400,
        &[("X-Amzn-ErrorType", "Not_A_Name")],
        r#"{"__type":"ThrottlingException"}"#,
    );
    assert_eq!(
        read(Provider::Ses, &headed),
        refusal(Kind::Refused, None),
        "a header that names nothing is not passed over for the body"
    );
}

#[test]
fn mailgun_names_no_code_and_its_420_is_a_rate_limit() {
    let said = |status| {
        json(
            status,
            r#"{"message":"Domain example.com is not allowed to send"}"#,
        )
    };
    assert_eq!(
        read(Provider::Mailgun, &said(420)),
        refusal(Kind::RateLimited, None)
    );
    assert_eq!(
        read(Provider::Mailgun, &said(400)),
        refusal(Kind::Refused, None)
    );
    assert_eq!(
        read(Provider::Mailgun, &said(401)),
        refusal(Kind::AuthFailed, None)
    );
    assert_eq!(
        read(Provider::Resend, &said(420)),
        refusal(Kind::Refused, None)
    );
}

#[test]
fn a_status_alone_names_the_kind_where_no_code_does() {
    for (status, kind) in [
        (301, Kind::Refused),
        (400, Kind::Refused),
        (401, Kind::AuthFailed),
        (403, Kind::AuthFailed),
        (404, Kind::Refused),
        (408, Kind::Transient),
        (413, Kind::TooLarge),
        (429, Kind::RateLimited),
        (500, Kind::ProviderDown),
        (502, Kind::ProviderDown),
        (599, Kind::ProviderDown),
    ] {
        for provider in [
            Provider::Postmark,
            Provider::Resend,
            Provider::Mailgun,
            Provider::Graph,
            Provider::Gmail,
            Provider::Ses,
        ] {
            assert_eq!(
                read(provider, &answer(status, &[], "<html>Bad Gateway</html>")),
                refusal(kind, None)
            );
        }
    }
}

#[test]
fn a_code_that_is_not_a_word_is_not_kept() {
    for code in ["", "has space", "a.b", "é", &"c".repeat(MOST_CODE + 1)] {
        let body = format!(r#"{{"name":"{code}"}}"#);
        assert_eq!(
            read(Provider::Resend, &json(422, &body)),
            refusal(Kind::Refused, None),
            "{code}"
        );
    }
    let body = format!(r#"{{"name":"{}"}}"#, "c".repeat(MOST_CODE));
    assert_eq!(
        read(Provider::Resend, &json(422, &body)),
        refusal(Kind::Refused, Some(&"c".repeat(MOST_CODE)))
    );
    assert_eq!(
        read(
            Provider::Resend,
            &json(422, r#"{"name":"a","name":"rate_limit_exceeded"}"#)
        ),
        refusal(Kind::Refused, None)
    );
    assert_eq!(
        read(
            Provider::Graph,
            &json(400, r#"{"error":"ErrorInvalidRecipients"}"#)
        ),
        refusal(Kind::Refused, None)
    );
}

#[test]
fn a_refusal_to_send_again_carries_the_wait_it_asked_for_and_no_other() {
    let waits = |status, kind| {
        let response = answer(
            status,
            &[
                ("Retry-After", "30"),
                ("X-RateLimit-Reset", "1700000000000"),
            ],
            "{}",
        );
        assert_eq!(
            read(Provider::Mailgun, &response),
            Err((kind, None, Some(Duration::from_secs(30))))
        );
    };
    waits(429, Kind::RateLimited);
    waits(420, Kind::RateLimited);
    waits(503, Kind::ProviderDown);
    waits(408, Kind::Transient);
    let refused = answer(400, &[("Retry-After", "30")], "{}");
    assert_eq!(
        read(Provider::Mailgun, &refused),
        refusal(Kind::Refused, None)
    );
    let reset = answer(429, &[("X-RateLimit-Reset", "1700000000000")], "{}");
    assert_eq!(
        read(Provider::Mailgun, &reset),
        refusal(Kind::RateLimited, None)
    );
}

#[test]
fn what_a_provider_said_is_kept_as_an_excerpt_with_its_credentials_withheld() {
    let body = r#"{"statusCode":401,"name":"validation_error","message":"API key is invalid: api_key=re_123456789abcdefghijklmnopqrstu"}"#;
    let error = api(Provider::Resend).read(&json(401, body)).unwrap_err();
    let said = error.said().unwrap().as_str();
    assert!(said.contains("API key is invalid"), "{said}");
    assert!(
        !said.contains("re_123456789abcdefghijklmnopqrstu"),
        "{said}"
    );
    assert!(!error.to_string().contains("API key"));
    let long = json(500, &format!(r#"{{"message":"{}"}}"#, "x".repeat(10_000)));
    let error = api(Provider::Resend).read(&long).unwrap_err();
    assert!(error.said().unwrap().as_str().chars().count() <= lunarlight_http::call::MOST_SAID + 1);
}
