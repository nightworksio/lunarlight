use std::time::Duration;

use lunarlight_secret::withheld::Quoted;

use super::*;

pub(crate) const KINDS: &[(Kind, &str)] = &[
    (Kind::BadUrl, "bad_url"),
    (Kind::BadDomain, "bad_domain"),
    (Kind::BadUser, "bad_user"),
    (Kind::BadCredentials, "bad_credentials"),
    (Kind::AsciiOnly, "ascii_only"),
    (Kind::BlindUnwritten, "blind_unwritten"),
    (Kind::TooManyRecipients, "too_many_recipients"),
    (Kind::TooLarge, "too_large"),
    (Kind::InlineWithoutHtml, "inline_without_html"),
    (Kind::BadTag, "bad_tag"),
    (Kind::BadThread, "bad_thread"),
    (Kind::BadId, "bad_id"),
    (Kind::HoldsBoundary, "holds_boundary"),
    (Kind::Unsupported, "unsupported"),
    (Kind::RejectedRecipient, "rejected_recipient"),
    (Kind::RateLimited, "rate_limited"),
    (Kind::AuthFailed, "auth_failed"),
    (Kind::ProviderDown, "provider_down"),
    (Kind::Transient, "transient"),
    (Kind::Refused, "refused"),
    (Kind::BadAnswer, "bad_answer"),
    (Kind::Unanswered, "unanswered"),
];

#[test]
fn every_kind_has_its_name_and_a_sentence_of_its_own() {
    let mut sentences = std::collections::BTreeSet::new();
    for &(kind, name) in KINDS {
        let error = Error::new(kind, Provider::Resend);
        assert_eq!((error.kind(), error.reason()), (name, kind));
        assert_eq!(
            error.transient(),
            matches!(
                kind,
                Kind::RateLimited | Kind::ProviderDown | Kind::Transient
            ),
            "{name}"
        );
        assert!(
            sentences.insert(kind.to_string()),
            "{name} says what another says"
        );
        assert_eq!(error.to_string(), format!("Resend: {kind}"));
        let id = match kind {
            Kind::BadCredentials => "http.credential.refused".to_owned(),
            Kind::InlineWithoutHtml => format!("mail.kind.{name}"),
            _ => format!("mail.vendors.kind.{name}"),
        };
        assert_eq!(lunarlight_said::Says::said(&kind).id(), id);
    }
}

#[test]
fn an_answer_is_said_by_its_status_its_code_and_its_wait_and_never_its_words() {
    let said = Quoted::new("Email address is not verified: team@example.org");
    let error = Error::new(Kind::RateLimited, Provider::Ses).answered(
        429,
        Some("TooManyRequestsException"),
        Some(Duration::from_millis(1500)),
        Some(said.clone()),
    );
    assert_eq!(
        error.to_string(),
        "Amazon SES: the provider refused for its rate limit or its quota (429 \
         TooManyRequestsException), and asked to wait 1.5 s"
    );
    assert_eq!(
        lunarlight_said::Says::said(&error).json(),
        r#"{"id":"mail.vendors.wait","arguments":{"fault":{"id":"mail.vendors.answered","arguments":{"fault":{"id":"mail.vendors.of","arguments":{"provider":"Amazon SES","fault":{"id":"mail.vendors.kind.rate_limited","arguments":{}}}},"status":429,"code":null}},"wait":"1.5"}}"#
    );
    assert_eq!(error.provider(), Provider::Ses);
    assert_eq!(error.status(), Some(429));
    assert_eq!(error.code(), Some("TooManyRequestsException"));
    assert_eq!(error.retry_after(), Some(Duration::from_millis(1500)));
    assert_eq!(error.said(), Some(&said));
    assert_eq!(error.sizes(), None);
    // A wait below a millionth of a second is written without an exponent, as the twins write it.
    let short = Error::new(Kind::RateLimited, Provider::Postmark).answered(
        429,
        None,
        Some(Duration::from_nanos(100)),
        None,
    );
    assert_eq!(
        short.to_string(),
        "Postmark: the provider refused for its rate limit or its quota (429), and asked to wait \
         0.0000001 s"
    );
    let bare = Error::new(Kind::Refused, Provider::Mailgun).answered(400, None, None, None);
    assert_eq!(
        bare.to_string(),
        "Mailgun: the provider refused the request (400)"
    );
    assert_eq!(
        lunarlight_said::Says::said(&bare).json(),
        r#"{"id":"mail.more.code","arguments":{"fault":{"id":"mail.vendors.of","arguments":{"provider":"Mailgun","fault":{"id":"mail.vendors.kind.refused","arguments":{}}}},"code":400}}"#
    );
    assert_eq!(
        (bare.code(), bare.retry_after(), bare.said()),
        (None, None, None)
    );
}

#[test]
fn a_size_says_whether_it_counts_bytes_or_recipients() {
    let large = Error::new(Kind::TooLarge, Provider::Graph).sized(3_000_001, 3_000_000);
    assert_eq!(
        large.to_string(),
        "Microsoft Graph: the message is larger than the provider takes: it is 3000001 bytes, \
         and may be 3000000"
    );
    assert_eq!(lunarlight_said::Says::said(&large).id(), "mail.more.sizes");
    assert_eq!(large.sizes(), Some((3_000_001, 3_000_000)));
    let many = Error::new(Kind::TooManyRecipients, Provider::Postmark).sized(51, 50);
    assert_eq!(
        many.to_string(),
        "Postmark: the message names more recipients than the provider takes: it is 51 \
         recipients, and may be 50"
    );
    assert_eq!(
        lunarlight_said::Says::said(&many).id(),
        "mail.vendors.recipients"
    );
    assert_eq!(large.status(), None);
}

#[test]
fn a_request_that_went_unanswered_says_how_far_it_got() {
    use lunarlight_secret::SecretText;

    let url = SecretText::plain("https://gmail.googleapis.com/send");
    for how in UnansweredKind::ALL {
        let http = HttpError::new(how, &url, "nothing answered");
        let error = Error::unanswered_as(Provider::Gmail, http.clone());
        assert_eq!(
            (error.reason(), error.unanswered(), error.status()),
            (Kind::Unanswered, Some(how), None)
        );
        // The client's account is kept whole, and is no part of the
        // message, nor beneath it.
        assert_eq!(error.unanswered_by(), Some(&http));
        assert_eq!(
            (error.code(), error.retry_after(), error.said()),
            (None, None, None)
        );
        assert!(std::error::Error::source(&error).is_none());
        assert_eq!(
            error.to_string(),
            format!("Gmail: the request got no answer ({})", how.name())
        );
        assert_eq!(
            lunarlight_said::Says::said(&error).id(),
            "mail.vendors.unanswered"
        );
        assert_eq!(error.transient(), !how.refused_before_sending(), "{how:?}");
        assert_eq!(error.perhaps_taken(), how.connected(), "{how:?}");
        assert!(error.elsewhere());
    }
    let refused = Error::new(Kind::Refused, Provider::Gmail);
    assert_eq!(
        (refused.unanswered(), refused.unanswered_by()),
        (None, None)
    );
    // A provider that answered is not one nothing answered.
    let answered = refused.answered(503, None, None, None);
    assert_eq!(
        (answered.unanswered(), answered.unanswered_by()),
        (None, None)
    );
    assert!(!answered.perhaps_taken());
    assert!(!Error::new(Kind::ProviderDown, Provider::Gmail).perhaps_taken());
}

#[test]
fn every_reason_but_a_recipient_s_and_an_unshown_inline_part_is_one_another_may_not_share() {
    for &(kind, name) in KINDS {
        let error = Error::new(kind, Provider::Postmark);
        assert_eq!(
            error.elsewhere(),
            !matches!(kind, Kind::RejectedRecipient | Kind::InlineWithoutHtml),
            "{name}"
        );
        assert!(!error.perhaps_taken(), "{name}");
    }
}
