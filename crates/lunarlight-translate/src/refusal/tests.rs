use std::time::Duration;

use lunarlight_http::Headers;
use lunarlight_secret::withheld::Quoted;
use serde_json::json;

use super::*;

fn refusal(service: Service, status: u16, body: &str) -> Error {
    refusal_with(service, status, Headers::new(), body)
}

fn refusal_with(service: Service, status: u16, headers: Headers, body: &str) -> Error {
    refused(
        &Response::new(status, headers, body.to_owned()),
        service,
        &Limits::new(),
    )
}

fn kind(service: Service, status: u16, body: &serde_json::Value) -> Kind {
    refusal(service, status, &body.to_string()).reason()
}

#[test]
fn a_body_is_read_in_any_of_the_services_shapes() {
    let google = told(&json!({ "error": {
        "code": 403, "message": "Billing", "status": "PERMISSION_DENIED",
        "details": [{ "reason": "BILLING_DISABLED" }, { "other": 1 }]
    }}));
    assert_eq!(google.message.as_deref(), Some("Billing"));
    assert_eq!(google.code, Some(403));
    assert_eq!(google.named, [Kind::Unauthorized, Kind::Quota]);
    let basic = told(&json!({ "error": { "errors": [
        { "reason": "keyInvalid", "location": "key" }, { "location": 1 }, {}
    ] } }));
    assert_eq!(basic.named, [Kind::Unauthorized]);
    assert_eq!(basic.located, ["key"]);
    let unknown =
        told(&json!({ "error": { "status": "INTERNAL", "errors": [{ "reason": "x" }] } }));
    assert!(unknown.named.is_empty(), "{unknown:?}");
    let libre = told(&json!({ "error": "xx is not supported" }));
    assert_eq!(libre.message.as_deref(), Some("xx is not supported"));
    let deepl = told(&json!({ "message": "Quota" }));
    assert_eq!(deepl.message.as_deref(), Some("Quota"));
    let nothing = told(&json!([1]));
    assert_eq!((nothing.message, nothing.code), (None, None));
    assert_eq!(nothing.named, Vec::<Kind>::new());
}

#[test]
fn each_word_google_writes_names_its_kind_and_no_other_word_names_one() {
    let words = [
        ("BILLING_DISABLED", Kind::Quota),
        ("dailyLimitExceeded", Kind::Quota),
        ("quotaExceeded", Kind::Quota),
        ("API_KEY_INVALID", Kind::Unauthorized),
        ("keyInvalid", Kind::Unauthorized),
        ("UNAUTHENTICATED", Kind::Unauthorized),
        ("PERMISSION_DENIED", Kind::Unauthorized),
        ("SERVICE_DISABLED", Kind::Unauthorized),
        ("ACCESS_TOKEN_EXPIRED", Kind::Unauthorized),
        ("RATE_LIMIT_EXCEEDED", Kind::RateLimited),
        ("rateLimitExceeded", Kind::RateLimited),
        ("userRateLimitExceeded", Kind::RateLimited),
        ("RESOURCE_EXHAUSTED", Kind::RateLimited),
    ];
    for (written, kind) in words {
        assert_eq!(word(written), Some(kind), "{written}");
    }
    for written in [
        "",
        "INTERNAL",
        "UNAVAILABLE",
        "backendError",
        "quotaexceeded",
        "KEYINVALID",
        "NOT_FOUND",
    ] {
        assert_eq!(word(written), None, "{written}");
    }
}

#[test]
fn the_words_are_weighed_in_one_order_wherever_they_are_written() {
    // A spent quota is told before a refused key, and a refused key before
    // a rate limit, whichever the body writes first.
    let spent = json!({ "error": {
        "status": "PERMISSION_DENIED",
        "details": [{ "reason": "RATE_LIMIT_EXCEEDED" }, { "reason": "BILLING_DISABLED" }]
    }});
    assert_eq!(kind(Service::Google, 429, &spent), Kind::Quota);
    let refused = json!({ "error": {
        "status": "RESOURCE_EXHAUSTED",
        "details": [{ "reason": "API_KEY_INVALID" }]
    }});
    assert_eq!(kind(Service::Google, 429, &refused), Kind::Unauthorized);
}

#[test]
fn azure_s_code_names_its_kind() {
    let codes = [
        (403_001, Kind::Quota),
        (400_003, Kind::UnsupportedLanguage),
        (400_023, Kind::UnsupportedLanguage),
        (400_035, Kind::UnsupportedLanguage),
        (400_050, Kind::TooLarge),
        (400_072, Kind::TooMany),
        (408_001, Kind::Overloaded),
        (503_999, Kind::Overloaded),
        (401_999, Kind::Unauthorized),
        (403_999, Kind::Unauthorized),
        (429_999, Kind::RateLimited),
        (500_999, Kind::ServerError),
    ];
    for (code, kind) in codes {
        assert_eq!(azure(code), Some(kind), "{code}");
    }
    for code in [400_000, 408_000, 502_000, 404_001, 0] {
        assert_eq!(azure(code), None, "{code}");
    }
}

#[test]
fn the_status_alone_reads_as_http_reads_it() {
    assert_eq!(by_status(Some(Refusal::Unauthorized)), Kind::Unauthorized);
    assert_eq!(by_status(Some(Refusal::Quota)), Kind::Quota);
    assert_eq!(by_status(Some(Refusal::RateLimited)), Kind::RateLimited);
    assert_eq!(by_status(Some(Refusal::Overloaded)), Kind::Overloaded);
    assert_eq!(by_status(Some(Refusal::TooLarge)), Kind::TooLarge);
    assert_eq!(by_status(Some(Refusal::Gone)), Kind::NotFound);
    assert_eq!(by_status(Some(Refusal::ServerError)), Kind::ServerError);
    assert_eq!(by_status(Some(Refusal::Rejected)), Kind::Rejected);
    assert_eq!(by_status(None), Kind::Rejected);
}

#[test]
fn the_words_are_read_before_the_status() {
    let quota = json!({ "error": { "errors": [{ "reason": "quotaExceeded" }] } });
    assert_eq!(kind(Service::GoogleBasic, 403, &quota), Kind::Quota);
    assert_eq!(kind(Service::DeepL, 456, &json!({})), Kind::Quota);
    let denied = json!({ "error": { "status": "PERMISSION_DENIED" } });
    assert_eq!(kind(Service::Google, 403, &denied), Kind::Unauthorized);
    // A key that is not valid is a `400` at Google, told by its reason.
    let invalid = json!({ "error": { "details": [{ "reason": "API_KEY_INVALID" }] } });
    assert_eq!(kind(Service::Google, 400, &invalid), Kind::Unauthorized);
    assert_eq!(kind(Service::Google, 400, &json!({})), Kind::Rejected);
    let rate = json!({ "error": { "status": "RESOURCE_EXHAUSTED" } });
    assert_eq!(kind(Service::Google, 403, &rate), Kind::RateLimited);
    assert_eq!(kind(Service::DeepL, 529, &json!({})), Kind::RateLimited);
    // DeepL's own statuses are DeepL's alone.
    assert_eq!(
        kind(Service::LibreTranslate, 456, &json!({})),
        Kind::Rejected
    );
    assert_eq!(kind(Service::Azure, 529, &json!({})), Kind::ServerError);
    // Azure's code is Azure's alone.
    let coded = json!({ "error": { "code": 403_001, "message": "Spent" } });
    assert_eq!(kind(Service::Azure, 403, &coded), Kind::Quota);
    assert_eq!(kind(Service::Google, 403, &coded), Kind::Unauthorized);
    let unknown = json!({ "error": { "code": 400_000, "message": "No" } });
    assert_eq!(kind(Service::Azure, 400, &unknown), Kind::Rejected);
}

#[test]
fn a_language_not_translated_is_told_by_the_sentence_each_service_writes() {
    let deepl = json!({ "message": "Value for 'Target_Lang' not supported." });
    assert_eq!(kind(Service::DeepL, 400, &deepl), Kind::UnsupportedLanguage);
    assert_eq!(kind(Service::Google, 400, &deepl), Kind::Rejected);
    assert_eq!(kind(Service::DeepL, 500, &deepl), Kind::ServerError);
    let libre = json!({ "error": "XX is not supported" });
    assert_eq!(
        kind(Service::LibreTranslate, 400, &libre),
        Kind::UnsupportedLanguage
    );
    assert_eq!(kind(Service::LibreTranslate, 399, &libre), Kind::Rejected);
    assert_eq!(kind(Service::DeepL, 400, &libre), Kind::Rejected);
    let within = json!({ "error": "xx is not supported here" });
    assert_eq!(kind(Service::LibreTranslate, 400, &within), Kind::Rejected);
    let unavailable =
        json!({ "error": "English (en) is not available as a target language from Irish (ga)" });
    assert_eq!(
        kind(Service::LibreTranslate, 400, &unavailable),
        Kind::UnsupportedLanguage
    );
    assert_eq!(
        kind(Service::LibreTranslate, 499, &unavailable),
        Kind::UnsupportedLanguage
    );
}

#[test]
fn a_language_google_does_not_translate_is_told_by_its_sentence() {
    for message in [
        "Target language is invalid.",
        "Source language is invalid.",
        "Request failed: TARGET LANGUAGE IS INVALID",
    ] {
        let google = json!({ "error": {
            "code": 400, "message": message, "status": "INVALID_ARGUMENT"
        }});
        assert_eq!(
            kind(Service::Google, 400, &google),
            Kind::UnsupportedLanguage,
            "{message}"
        );
        assert_eq!(kind(Service::Google, 500, &google), Kind::ServerError);
        assert_eq!(kind(Service::GoogleBasic, 400, &google), Kind::Rejected);
    }
    let other =
        json!({ "error": { "message": "Target language can't be equal to source language." } });
    assert_eq!(kind(Service::Google, 400, &other), Kind::Rejected);
    // A refused key is told before the language its sentence names.
    let key = json!({ "error": {
        "message": "Target language is invalid.",
        "details": [{ "reason": "API_KEY_INVALID" }]
    }});
    assert_eq!(kind(Service::Google, 400, &key), Kind::Unauthorized);
}

#[test]
fn a_language_google_basic_does_not_translate_is_an_invalid_target_or_source() {
    let invalid = |located: &[&str]| {
        let errors: Vec<_> = located
            .iter()
            .map(|location| json!({ "reason": "invalid", "location": location }))
            .collect();
        json!({ "error": { "code": 400, "message": "Invalid Value", "errors": errors } })
    };
    let languages: [&[&str]; 4] = [&[], &["target"], &["source"], &["target", "source"]];
    for located in languages {
        assert_eq!(
            kind(Service::GoogleBasic, 400, &invalid(located)),
            Kind::UnsupportedLanguage,
            "{located:?}"
        );
    }
    let others: [&[&str]; 4] = [&["q"], &["format"], &["target", "q"], &["Target"]];
    for located in others {
        assert_eq!(
            kind(Service::GoogleBasic, 400, &invalid(located)),
            Kind::Rejected,
            "{located:?}"
        );
    }
    let unlocated =
        json!({ "error": { "message": "INVALID VALUE", "errors": [{ "reason": "invalid" }] } });
    assert_eq!(
        kind(Service::GoogleBasic, 400, &unlocated),
        Kind::UnsupportedLanguage
    );
    let worded = json!({ "error": { "message": "Invalid Value given" } });
    assert_eq!(kind(Service::GoogleBasic, 400, &worded), Kind::Rejected);
    assert_eq!(
        kind(Service::GoogleBasic, 500, &invalid(&[])),
        Kind::ServerError
    );
    assert_eq!(kind(Service::Google, 400, &invalid(&[])), Kind::Rejected);
}

#[test]
fn what_was_said_is_quoted_and_a_wait_kept_where_one_cures_it() {
    let error = refusal(Service::DeepL, 403, "{\"message\":\"Wrong endpoint\"}");
    assert_eq!(
        (error.status(), error.said().map(Quoted::as_str)),
        (Some(403), Some("Wrong endpoint"))
    );
    let plain = refusal(Service::DeepL, 500, "oops");
    assert_eq!(plain.said().map(Quoted::as_str), Some("oops"));
    let silent = refusal(Service::DeepL, 500, "{}");
    assert_eq!(silent.said(), None);
    let empty = refused(
        &Response::new(500, Headers::new(), "x").within(0),
        Service::DeepL,
        &Limits::new(),
    );
    assert_eq!(empty.said(), None);
    let wait = Headers::received([("Retry-After", "2")]);
    let rate = refusal_with(Service::DeepL, 429, wait.clone(), "{}");
    assert_eq!(
        (rate.reason(), rate.retry_after()),
        (Kind::RateLimited, Some(Duration::from_secs(2)))
    );
    let busy = refusal_with(Service::DeepL, 503, wait.clone(), "{}");
    assert_eq!(
        (busy.reason(), busy.retry_after()),
        (Kind::Overloaded, Some(Duration::from_secs(2)))
    );
    let other = refusal_with(Service::DeepL, 500, wait, "{}");
    assert_eq!(
        (other.reason(), other.retry_after()),
        (Kind::ServerError, None)
    );
}

#[test]
fn what_was_said_is_quoted_within_the_characters_the_limits_quote() {
    let said = |limits: Limits, body: &str| {
        refused(
            &Response::new(400, Headers::new(), body.to_owned()),
            Service::DeepL,
            &limits,
        )
        .said()
        .map(|said| said.as_str().to_owned())
    };
    let message = "{\"message\":\"abcdef\"}";
    assert_eq!(said(Limits::new(), message).as_deref(), Some("abcdef"));
    assert_eq!(
        said(Limits::new().excerpt(3), message).as_deref(),
        Some("abc")
    );
    assert_eq!(said(Limits::new().excerpt(0), message), None);
    // A body that is no JSON is quoted itself, within the same characters.
    assert_eq!(
        said(Limits::new().excerpt(3), "oops").as_deref(),
        Some("oop")
    );
    assert_eq!(said(Limits::new().excerpt(0), "oops"), None);
    assert_eq!(said(Limits::new(), " \n"), None);
    // JSON with no message says nothing to quote.
    assert_eq!(said(Limits::new(), "{}"), None);
}
