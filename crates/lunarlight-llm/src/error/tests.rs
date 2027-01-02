use std::collections::BTreeSet;

use lunarlight_http::HttpError;
use lunarlight_said::Says;
use lunarlight_secret::SecretText;

use super::*;

#[test]
fn every_kind_has_its_name_and_a_sentence_of_its_own() {
    let kinds = [
        (Kind::BadUrl, "bad_url", true),
        (Kind::BadKey, "bad_key", true),
        (Kind::BadModel, "bad_model", true),
        (Kind::BadName, "bad_name", true),
        (Kind::BadSchema, "bad_schema", true),
        (Kind::BadMessages, "bad_messages", true),
        (Kind::BadSetting, "bad_setting", true),
        (Kind::BadQuestions, "bad_questions", true),
        (Kind::Unsupported, "unsupported", true),
        (Kind::Unauthorized, "unauthorized", false),
        (Kind::RateLimited, "rate_limited", false),
        (Kind::Quota, "quota", false),
        (Kind::Overloaded, "overloaded", false),
        (Kind::ContextTooLong, "context_too_long", false),
        (Kind::Rejected, "rejected", false),
        (Kind::ServerError, "server_error", false),
        (Kind::TooLong, "too_long", false),
        (Kind::TooDeep, "too_deep", false),
        (Kind::Malformed, "malformed", false),
        (Kind::Refused, "refused", false),
        (Kind::CutOff, "cut_off", false),
        (Kind::NotJson, "not_json", false),
        (Kind::OffSchema, "off_schema", false),
        (
            Kind::Unanswered(UnansweredKind::TimedOut),
            "unanswered",
            false,
        ),
    ];
    let mut sentences = BTreeSet::new();
    for (kind, name, unasked) in kinds {
        let error = InferError::new(kind);
        assert_eq!(error.kind(), name);
        assert_eq!(error.reason(), kind);
        assert_eq!(kind.unasked(), unasked, "{name}");
        assert!(
            sentences.insert(kind.to_string()),
            "{name} says what another says"
        );
        assert_eq!(Says::said(&error), kind.said());
        let id = Says::said(&kind).id();
        match kind {
            Kind::BadKey => assert_eq!(id, Credential::refused().said().id()),
            _ => assert_eq!(id, format!("llm.kind.{name}")),
        }
    }
}

#[test]
fn what_is_known_is_shown_after_the_reason() {
    let usage = Usage {
        input: 12,
        output: 3,
    };
    let error = InferError::answered(Kind::RateLimited, 429)
        .waiting(Some(Duration::from_secs(30)))
        .saying(Some(Quoted::new("slow down")));
    assert_eq!(error.status(), Some(429));
    assert_eq!(error.retry_after(), Some(Duration::from_secs(30)));
    assert_eq!(error.said().map(Quoted::as_str), Some("slow down"));
    assert_eq!(
        error.to_string(),
        "the provider's rate limit was reached (429); wait 30s: slow down"
    );
    assert_eq!(
        Says::said(&error).json(),
        concat!(
            r#"{"id":"http.answer.said","arguments":{"fault":{"id":"llm.part.wait","#,
            r#""arguments":{"what":{"id":"http.answer.status","arguments":{"fault":"#,
            r#"{"id":"llm.kind.rate_limited","arguments":{}},"status":429}},"#,
            r#""seconds":30}},"said":null}}"#
        )
    );
    let off = InferError::new(Kind::OffSchema)
        .placed("/priority".to_owned(), "enum")
        .stopped(Some("end_turn".to_owned()), Some(usage));
    assert_eq!((off.at(), off.keyword()), (Some("/priority"), Some("enum")));
    assert_eq!((off.stop(), off.usage()), (Some("end_turn"), Some(usage)));
    assert_eq!(
        off.to_string(),
        "what the model wrote does not meet the schema at `/priority`, by `enum`, stopping for `end_turn`"
    );
    assert_eq!(
        Says::said(&off).json(),
        concat!(
            r#"{"id":"llm.part.stop","arguments":{"what":{"id":"llm.part.place","#,
            r#""arguments":{"what":{"id":"llm.kind.off_schema","arguments":{}},"#,
            r#""at":null,"keyword":null}},"stop":null}}"#
        )
    );
    let bare = InferError::new(Kind::Quota);
    assert_eq!(bare.to_string(), "the account has spent what it may");
    assert_eq!(
        (
            bare.status(),
            bare.retry_after(),
            bare.said(),
            bare.at(),
            bare.keyword()
        ),
        (None, None, None, None, None)
    );
    assert_eq!((bare.stop(), bare.usage()), (None, None));
    let cut = InferError::new(Kind::CutOff).stopped(Some("max_tokens".to_owned()), None);
    assert_eq!((cut.stop(), cut.usage()), (Some("max_tokens"), None));
    let counted = InferError::new(Kind::CutOff).stopped(None, Some(usage));
    assert_eq!((counted.stop(), counted.usage()), (None, Some(usage)));
}

#[test]
fn an_unanswered_request_keeps_the_client_s_account() {
    let url = SecretText::plain("https://api.anthropic.com/v1/messages");
    let http = HttpError::new(UnansweredKind::Unconnected, &url, "refused");
    let error = InferError::from(http.clone());
    assert_eq!(
        error.reason(),
        Kind::Unanswered(UnansweredKind::Unconnected)
    );
    assert_eq!(error.unanswered_by(), Some(&http));
    assert_eq!(error.to_string(), format!("nothing answered: {http}"));
    assert_eq!(Says::said(&error).id(), "http.answer.unanswered");
    assert_eq!(InferError::new(Kind::Quota).unanswered_by(), None);
}
