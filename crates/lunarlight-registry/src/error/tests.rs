use std::collections::BTreeSet;

use lunarlight_http::HttpError;
use lunarlight_said::Says;
use lunarlight_secret::SecretText;

use super::*;

#[test]
fn every_kind_has_its_name_and_a_sentence_of_its_own() {
    let kinds = [
        (Kind::BadUrl, "bad_url"),
        (Kind::BadName, "bad_name"),
        (Kind::BadNamespace, "bad_namespace"),
        (Kind::BadToken, "bad_token"),
        (Kind::Unsupported, "unsupported"),
        (Kind::NoAgent, "no_agent"),
        (Kind::Malformed, "malformed"),
        (Kind::TooLong, "too_long"),
        (Kind::TooMany, "too_many"),
        (Kind::UnknownFormat, "unknown_format"),
        (Kind::Outside, "outside"),
        (Kind::NoToken, "no_token"),
        (Kind::Unauthorized, "unauthorized"),
        (Kind::Forbidden, "forbidden"),
        (Kind::RateLimited, "rate_limited"),
        (Kind::Answered, "answered"),
        (Kind::Unanswered(UnansweredKind::TimedOut), "unanswered"),
    ];
    let mut sentences = BTreeSet::new();
    for (kind, name) in kinds {
        let error = Error::new(kind);
        assert_eq!(error.kind(), name);
        assert_eq!(error.reason(), kind);
        assert!(
            sentences.insert(kind.to_string()),
            "{name} says what another says"
        );
        assert_eq!(Says::said(&error), kind.said());
        let id = kind.said().id();
        match kind {
            Kind::BadToken => assert_eq!(id, Credential::refused().said().id()),
            _ => assert_eq!(id, format!("registry.kind.{name}")),
        }
    }
}

#[test]
fn what_the_registry_answered_follows_the_reason() {
    let error = Error::answered(Kind::RateLimited, 429, Some(Quoted::new("slow down")))
        .waiting(Some(Duration::from_secs(30)));
    assert_eq!(error.status(), Some(429));
    assert_eq!(error.retry_after(), Some(Duration::from_secs(30)));
    assert_eq!(error.said().map(Quoted::as_str), Some("slow down"));
    assert_eq!(
        error.to_string(),
        "the registry's rate limit was reached (429); it resets in 30s: slow down"
    );
    assert_eq!(
        Says::said(&error).json(),
        concat!(
            r#"{"id":"registry.part.words","arguments":{"what":{"id":"registry.part.resets","#,
            r#""arguments":{"what":{"id":"http.answer.status","arguments":{"fault":"#,
            r#"{"id":"registry.kind.rate_limited","arguments":{}},"status":429}},"#,
            r#""seconds":30}},"words":null}}"#
        )
    );
    let bare = Error::new(Kind::Malformed);
    assert_eq!(
        bare.to_string(),
        "the registry's answer is not what it should be"
    );
    assert_eq!(
        (bare.status(), bare.retry_after(), bare.said()),
        (None, None, None)
    );
}

#[test]
fn a_listing_refused_for_a_name_says_which() {
    let error = Error::outside("evil/b");
    assert_eq!(error.reason(), Kind::Outside);
    assert_eq!(error.named().map(Quoted::as_str), Some("evil/b"));
    assert_eq!(
        error.to_string(),
        "the listing names a package outside the namespace: evil/b"
    );
    assert_eq!(Says::said(&error).id(), "registry.part.named");
    assert!(!Says::said(&error).json().contains("evil"));
    let secret = Error::outside("evil/b?token=hunter2");
    assert!(!secret.to_string().contains("hunter2"), "{secret}");
    assert!(!format!("{secret:?}").contains("hunter2"));
    let long = Error::outside(&"é".repeat(MOST_NAME.saturating_mul(2)));
    let kept = long.named().map(|name| name.as_str().chars().count());
    assert_eq!(kept, Some(MOST_NAME));
    assert_eq!(Error::outside(" ").named(), None);
    assert_eq!(Error::new(Kind::Malformed).named(), None);
}

#[test]
fn an_unanswered_request_keeps_the_client_s_account() {
    let url = SecretText::plain("https://registry.npmjs.org/left-pad");
    let http = HttpError::new(UnansweredKind::Unconnected, &url, "refused");
    let error = Error::from(http.clone());
    assert_eq!(
        error.reason(),
        Kind::Unanswered(UnansweredKind::Unconnected)
    );
    assert_eq!(error.unanswered_by(), Some(&http));
    assert_eq!(error.to_string(), format!("nothing answered: {http}"));
    assert_eq!(Says::said(&error).id(), "http.answer.unanswered");
    assert_eq!(Error::new(Kind::Malformed).unanswered_by(), None);
}
