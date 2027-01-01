use std::collections::BTreeSet;

use lunarlight_http::{HttpError, TooLong};
use lunarlight_said::Says;
use lunarlight_secret::SecretText;

use super::*;

#[test]
fn every_kind_has_its_name_and_a_sentence_of_its_own() {
    let kinds = [
        (Kind::BadUrl, "bad_url", false),
        (Kind::BadKey, "bad_key", false),
        (Kind::BadProject, "bad_project", false),
        (Kind::BadRegion, "bad_region", false),
        (Kind::BadGlossary, "bad_glossary", false),
        (Kind::BadLanguage, "bad_language", false),
        (Kind::NoTexts, "no_texts", false),
        (Kind::Unsupported, "unsupported", false),
        (Kind::TooMany, "too_many", false),
        (Kind::TooLarge, "too_large", false),
        (Kind::Unauthorized, "unauthorized", false),
        (Kind::RateLimited, "rate_limited", true),
        (Kind::Quota, "quota", false),
        (Kind::Overloaded, "overloaded", true),
        (Kind::UnsupportedLanguage, "unsupported_language", false),
        (Kind::NotFound, "not_found", false),
        (Kind::Rejected, "rejected", false),
        (Kind::ServerError, "server_error", true),
        (Kind::TooLong, "too_long", false),
        (Kind::TooDeep, "too_deep", false),
        (Kind::Malformed, "malformed", false),
        (
            Kind::Unanswered(UnansweredKind::TimedOut),
            "unanswered",
            true,
        ),
    ];
    let mut sentences = BTreeSet::new();
    for (kind, name, passes) in kinds {
        let error = Error::new(kind);
        assert_eq!(error.kind(), name);
        assert_eq!(error.reason(), kind);
        assert_eq!(kind.passes(), passes, "{name}");
        assert!(
            sentences.insert(kind.to_string()),
            "{name} says what another says"
        );
        assert_eq!(Says::said(&error), kind.said());
        let id = Says::said(&kind).id();
        match kind {
            Kind::BadKey => assert_eq!(id, Credential::refused().said().id()),
            _ => assert_eq!(id, format!("translate.kind.{name}")),
        }
    }
}

#[test]
fn what_is_known_is_shown_after_the_reason() {
    let error = Error::answered(Kind::RateLimited, 429)
        .about(3)
        .waiting(Some(Duration::from_secs(30)))
        .saying(Some(Quoted::new("slow down")));
    assert_eq!(error.status(), Some(429));
    assert_eq!(error.text(), Some(3));
    assert_eq!(error.retry_after(), Some(Duration::from_secs(30)));
    assert_eq!(error.said().map(Quoted::as_str), Some("slow down"));
    assert_eq!(
        error.to_string(),
        "the service's rate limit was reached (429), text 3; wait 30s: slow down"
    );
    assert_eq!(
        Says::said(&error).json(),
        concat!(
            r#"{"id":"translate.part.words","arguments":{"what":{"id":"translate.part.wait","#,
            r#""arguments":{"what":{"id":"translate.part.text","arguments":{"what":"#,
            r#"{"id":"http.answer.status","arguments":{"fault":{"id":"translate.kind.rate_limited","#,
            r#""arguments":{}},"status":429}},"index":3}},"seconds":30}},"words":null}}"#
        )
    );
    let bare = Error::new(Kind::Quota);
    assert_eq!(bare.to_string(), "the account has spent what it may");
    assert_eq!(
        (
            bare.status(),
            bare.retry_after(),
            bare.text(),
            bare.said(),
            bare.most()
        ),
        (None, None, None, None, None)
    );
}

#[test]
fn an_answer_too_long_names_the_limit_that_held() {
    let long = TooLong::new(10);
    let error = Error::from(long);
    assert_eq!(error.reason(), Kind::TooLong);
    assert_eq!(error.most(), Some(10));
    assert_eq!(
        error.to_string(),
        format!(
            "the service's answer is longer than is read{}",
            long.clause()
        )
    );
}

#[test]
fn an_unanswered_request_keeps_the_client_s_account() {
    let url = SecretText::plain("https://api.deepl.com/v2/translate");
    let http = HttpError::new(UnansweredKind::Unconnected, &url, "refused");
    let error = Error::from(http.clone());
    assert_eq!(
        error.reason(),
        Kind::Unanswered(UnansweredKind::Unconnected)
    );
    assert_eq!(error.unanswered_by(), Some(&http));
    assert_eq!(error.to_string(), format!("nothing answered: {http}"));
    assert_eq!(Says::said(&error).id(), "http.answer.unanswered");
    assert_eq!(Error::new(Kind::Quota).unanswered_by(), None);
}

#[test]
fn a_kind_is_named_by_its_name_and_shown_by_its_sentence() {
    assert_eq!(Kind::NoTexts.name(), "no_texts");
    assert_eq!(Kind::NoTexts.to_string(), "there is no text to translate");
    assert_eq!(Kind::BadKey.name(), "bad_key");
    assert_eq!(Kind::BadKey.to_string(), Credential::REFUSED);
}
