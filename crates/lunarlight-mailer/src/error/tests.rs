use std::time::Duration;

use lunarlight_mail::Mailbox;

use super::*;
use crate::testing::refusal;

const EVERY: [(MailErrorKind, &str); 11] = [
    (MailErrorKind::BadDomain, "bad_domain"),
    (MailErrorKind::BadServer, "bad_server"),
    (MailErrorKind::NoProvider, "no_provider"),
    (MailErrorKind::Unsigned, "unsigned"),
    (MailErrorKind::BadCallback, "bad_callback"),
    (MailErrorKind::Unmarked, "unmarked"),
    (MailErrorKind::Marked, "marked"),
    (MailErrorKind::Unworded, "unworded"),
    (MailErrorKind::BadMail, "bad_mail"),
    (MailErrorKind::Unrandom, "unrandom"),
    (MailErrorKind::Undelivered, "undelivered"),
];

/// What `lunarlight-mail` says of an address that holds nothing.
fn empty() -> lunarlight_mail::Error {
    Mailbox::parse("").unwrap_err()
}

#[test]
fn every_kind_has_a_name_and_a_sentence_of_its_own() {
    let mut sentences = Vec::new();
    for (kind, name) in EVERY {
        assert_eq!(kind.name(), name);
        let error = MailError::new(kind);
        assert_eq!(error.reason(), kind);
        assert_eq!(error.kind(), name);
        let sentence = kind.to_string();
        assert_ne!(sentence, "", "{name}");
        assert_eq!(error.to_string(), sentence, "{name}");
        assert_eq!(
            lunarlight_said::Says::said(&error).id(),
            format!("mailer.kind.{name}")
        );
        assert!(
            !sentences.contains(&sentence),
            "{name} says what another does"
        );
        sentences.push(sentence);
    }
    assert_eq!(
        MailErrorKind::Undelivered.to_string(),
        "the mail was not sent"
    );
    assert_eq!(
        MailErrorKind::BadDomain.to_string(),
        "the domain a message's id is written at is no host name"
    );
}

#[test]
fn an_error_of_a_kind_alone_holds_nothing_else_and_never_passes() {
    let error = MailError::new(MailErrorKind::NoProvider);
    assert_eq!(error.notice(), None);
    assert_eq!(error.engine(), None);
    assert_eq!(error.providers(), [] as [vendors::Error; 0]);
    assert!(!error.transient());
    assert_eq!(error.retry_after(), None);
    assert!(!error.perhaps_sent());
    let failure = error.failure();
    assert_eq!(failure.kind(), "never");
    assert_eq!(failure.reason(), "the mail is sent through no provider");
}

#[test]
fn a_transport_of_the_applications_own_says_whether_the_same_may_pass() {
    let (again, never) = (MailError::undelivered(true), MailError::undelivered(false));
    assert_eq!(again.reason(), MailErrorKind::Undelivered);
    assert_eq!(never.reason(), MailErrorKind::Undelivered);
    assert!(again.transient());
    assert!(!never.transient());
    assert_ne!(again, never);
    assert_eq!(again.failure().kind(), "again");
    assert!(again.failure().passes());
    assert_eq!(never.failure().kind(), "never");
    assert_eq!(again.to_string(), "the mail was not sent");
    assert!(!again.perhaps_sent());
    assert_eq!(again.retry_after(), None);
    assert_eq!(again.engine(), None);
    assert_eq!(again.providers(), [] as [vendors::Error; 0]);
}

#[test]
fn what_the_engine_refused_is_kept_and_said_after_the_kind() {
    let error = MailError::said(MailErrorKind::BadMail, empty());
    assert_eq!(error.reason(), MailErrorKind::BadMail);
    assert_eq!(error.engine(), Some(&empty()));
    assert_eq!(
        error.engine().map(lunarlight_mail::Error::kind),
        Some("empty")
    );
    assert_eq!(error.providers(), [] as [vendors::Error; 0]);
    assert_eq!(
        error.to_string(),
        "the mail is not one that is written: it is empty"
    );
    assert_eq!(
        lunarlight_said::Says::said(&error).json(),
        r#"{"id":"mailer.because","arguments":{"fault":{"id":"mailer.kind.bad_mail","arguments":{}},"reason":{"id":"mail.kind.empty","arguments":{}}}}"#
    );
    assert!(!error.transient());
    assert!(!error.perhaps_sent());
    assert_eq!(error.failure().kind(), "never");
    assert_ne!(error, MailError::new(MailErrorKind::BadMail));
}

#[test]
fn each_providers_refusal_is_kept_and_said_in_turn() {
    let (limited, refused) = (refusal(429, Some("30")), refusal(422, None));
    let error = MailError::refused(vec![limited.clone(), refused.clone()]);
    assert_eq!(error.reason(), MailErrorKind::Undelivered);
    assert_eq!(error.providers(), [limited, refused]);
    assert_eq!(error.engine(), None);
    assert_eq!(
        error.to_string(),
        "the mail was not sent; Postmark: the provider refused for its rate limit or its quota \
         (429), and asked to wait 30 s; Postmark: the provider refused the request (422)"
    );
    let json = lunarlight_said::Says::said(&error).json();
    let within = r#"{"id":"mailer.and_provider","arguments":{"fault":{"id":"mailer.and_provider","arguments":{"fault":{"id":"mailer.kind.undelivered""#;
    assert!(json.starts_with(within), "{json}");
    assert!(json.contains(r#""refused":{"id":"mail.vendors.wait""#));
    assert!(json.contains(r#""refused":{"id":"mail.more.code""#));
    assert!(!error.perhaps_sent());
}

#[test]
fn a_mail_one_provider_may_take_later_is_tried_again() {
    let down = MailError::refused(vec![refusal(422, None), refusal(500, None)]);
    assert!(down.transient());
    assert_eq!(down.retry_after(), None);
    assert_eq!(down.failure().kind(), "again");
    let refused = MailError::refused(vec![refusal(422, None), refusal(401, None)]);
    assert!(!refused.transient());
    assert_eq!(refused.failure().kind(), "never");
    assert!(!MailError::refused(Vec::new()).transient());
}

#[test]
fn the_shortest_wait_a_provider_asked_for_is_the_wait() {
    let waits = vec![
        refusal(429, Some("30")),
        refusal(422, None),
        refusal(503, Some("10")),
        refusal(429, Some("20")),
    ];
    let error = MailError::refused(waits);
    assert_eq!(error.retry_after(), Some(Duration::from_secs(10)));
    let failure = error.failure();
    assert_eq!(failure.kind(), "after");
    assert_eq!(failure.named(), Some(Duration::from_secs(10)));
    assert!(
        failure
            .reason()
            .starts_with("the mail was not sent; Postmark: ")
    );
    let one = MailError::refused(vec![refusal(429, Some("30"))]);
    assert_eq!(one.retry_after(), Some(Duration::from_secs(30)));
}

#[test]
fn the_notice_an_error_is_about_is_said_after_its_kind() {
    let error = MailError::unworded("reset");
    assert_eq!(error.reason(), MailErrorKind::Unworded);
    assert_eq!(error.notice(), Some("reset"));
    assert_eq!(error.to_string(), "a notice has no wording (reset)");
    assert_eq!(
        lunarlight_said::Says::said(&error).json(),
        r#"{"id":"mailer.of_notice","arguments":{"fault":{"id":"mailer.kind.unworded","arguments":{}},"notice":"reset"}}"#
    );
    assert!(!error.transient());
    assert_ne!(error, MailError::unworded("verify"));
    assert_eq!(MailError::new(MailErrorKind::Unworded).notice(), None);
}

#[test]
fn an_error_is_shown_by_its_kind_and_its_sentence_alone() {
    let error = MailError::refused(vec![refusal(429, Some("30"))]);
    assert_eq!(
        format!("{error:?}"),
        "MailError { kind: \"undelivered\", said: \"the mail was not sent; Postmark: the provider \
         refused for its rate limit or its quota (429), and asked to wait 30 s\" }"
    );
    let source: &dyn std::error::Error = &error;
    assert_eq!(source.to_string(), error.to_string());
}
