use std::time::Duration;

use super::*;

const KINDS: [Kind; 34] = [
    Kind::NoTitle,
    Kind::BadLink,
    Kind::BadUrl,
    Kind::BadPlace,
    Kind::BadToken,
    Kind::BadLanguage,
    Kind::BadPriority,
    Kind::BadTag,
    Kind::BadMarker,
    Kind::BadCommand,
    Kind::BadId,
    Kind::Unsupported,
    Kind::Markdown,
    Kind::TooNarrow,
    Kind::TooManyParts,
    Kind::NoPart,
    Kind::Unthreaded,
    Kind::NoKey,
    Kind::NoToken,
    Kind::RateLimited,
    Kind::AuthFailed,
    Kind::Gone,
    Kind::TooLarge,
    Kind::Down,
    Kind::Refused,
    Kind::Unvouched,
    Kind::Unread,
    Kind::BadButton,
    Kind::TooManyButtons,
    Kind::BadName,
    Kind::TooManyChoices,
    Kind::BadProfile,
    Kind::BadPayload,
    Kind::BadReason,
];

#[test]
fn each_kind_has_a_name_of_its_own_and_says_what_it_is() {
    let names: Vec<&str> = KINDS.iter().map(|kind| kind.name()).collect();
    assert_eq!(
        names,
        [
            "no_title",
            "bad_link",
            "bad_url",
            "bad_place",
            "bad_token",
            "bad_language",
            "bad_priority",
            "bad_tag",
            "bad_marker",
            "bad_command",
            "bad_id",
            "unsupported",
            "markdown",
            "too_narrow",
            "too_many_parts",
            "no_part",
            "unthreaded",
            "no_key",
            "no_token",
            "rate_limited",
            "auth_failed",
            "gone",
            "too_large",
            "down",
            "refused",
            "unvouched",
            "unread",
            "bad_button",
            "too_many_buttons",
            "bad_name",
            "too_many_choices",
            "bad_profile",
            "bad_payload",
            "bad_reason",
        ]
    );
    for kind in KINDS {
        let id = kind.said().id().to_owned();
        if kind == Kind::BadToken {
            assert_eq!(id, Credential::refused().said().id());
        } else {
            assert_eq!(id, format!("chat.reason.{}", kind.name()));
        }
        assert_eq!(Says::said(&Error::new(kind)), kind.said());
    }
    let said: std::collections::BTreeSet<String> = KINDS.iter().map(ToString::to_string).collect();
    assert_eq!(said.len(), KINDS.len());
}

#[test]
fn an_error_names_its_vendor_its_answer_and_its_sizes_and_never_what_was_said() {
    let said = Quoted::new("token xoxb-1234-secret was refused");
    let error = Error::of(Kind::RateLimited, Vendor::Discord).answered(
        429,
        Some("0"),
        Some(Duration::from_millis(1_500)),
        Some(said.clone()),
    );
    assert_eq!(error.reason(), Kind::RateLimited);
    assert_eq!(error.kind(), "rate_limited");
    assert_eq!(error.vendor(), Some(Vendor::Discord));
    assert_eq!(error.status(), Some(429));
    assert_eq!(error.code(), Some("0"));
    assert_eq!(error.retry_after(), Some(Duration::from_millis(1_500)));
    assert_eq!(error.said(), Some(&said));
    assert!(error.transient());
    assert_eq!(
        error.to_string(),
        "Discord: the vendor refused for its rate limit (429): 0, and asked to wait 1.5 s"
    );
    let bare = Error::of(Kind::Refused, Vendor::Teams).answered(400, None, None, None);
    assert_eq!(
        bare.to_string(),
        "Microsoft Teams: the vendor refused the request (400)"
    );
    assert!(!bare.transient());
    assert!(Error::of(Kind::Down, Vendor::Slack).transient());
}

#[test]
fn an_error_of_no_vendor_or_of_sizes_says_so() {
    let error = Error::new(Kind::NoTitle);
    assert_eq!(error.vendor(), None);
    assert_eq!(error.status(), None);
    assert_eq!(error.code(), None);
    assert_eq!(error.said(), None);
    assert_eq!(error.markdown(), None);
    assert_eq!(error.sizes(), None);
    assert_eq!(error.to_string(), "the post has no title");
    let sized = Error::of(Kind::TooManyParts, Vendor::Slack).sized(12, 10);
    assert_eq!(sized.sizes(), Some((12, 10)));
    assert_eq!(
        sized.to_string(),
        "Slack: the post is cut into more messages than the limits allow: it is 12 messages, and may be 10"
    );
    // A count is of what its kind names, and a length of no unit: the
    // vendor counts each bound its own way.
    for (kind, said) in [
        (
            Kind::TooManyMentions,
            "Slack: the post names more mentions than a message takes: it is 12 mentions, and may be 10",
        ),
        (
            Kind::TooManyButtons,
            "Slack: the message carries more buttons than the vendor shows: it is 12 buttons, and may be 10",
        ),
        (
            Kind::TooManyChoices,
            "Slack: more choices, options or commands are given than the vendor takes: it is 12, and may be 10",
        ),
        (
            Kind::TooNarrow,
            "Slack: a piece of the post that is never cut is longer than a message may be: it is 12, and may be 10",
        ),
    ] {
        assert_eq!(
            Error::of(kind, Vendor::Slack).sized(12, 10).to_string(),
            said
        );
    }
}

#[test]
fn markdown_that_cannot_be_read_is_named_by_its_own_kind() {
    use lunarlight_lines::Measure;
    use lunarlight_markdown::chat::{Escape, Links, Profile};

    let narrow = Profile::new(Escape::Neutral, Links::Spelled)
        .length(Measure::Chars, 1)
        .chunk("e\u{301}")
        .map(|_| ())
        .unwrap_err();
    let error = Error::unreadable(&narrow, Vendor::Matrix);
    assert_eq!(error.reason(), Kind::TooNarrow);
    assert_eq!(error.markdown(), None);
    let large = Profile::new(Escape::Neutral, Links::Spelled)
        .limits(lunarlight_markdown::Limits::default().bytes(2))
        .convert("abc")
        .unwrap_err();
    let error = Error::unreadable(&large, Vendor::Matrix);
    assert_eq!(error.reason(), Kind::Markdown);
    assert_eq!(error.markdown(), Some(large.reason()));
    assert_eq!(
        error.to_string(),
        format!("Matrix: the Markdown cannot be read ({})", large.kind())
    );
}

#[test]
fn an_error_keeps_the_vendor_s_sentence_apart_and_names_the_scopes_it_needs() {
    let error = Error::of(Kind::AuthFailed, Vendor::Slack)
        .answered(200, Some("missing_scope"), None, None)
        .worded(
            Some(Quoted::new("Missing Permissions")),
            Some("chat:write".to_owned()),
        );
    assert_eq!(
        error.message().map(Quoted::as_str),
        Some("Missing Permissions")
    );
    assert_eq!(error.needed(), Some("chat:write"));
    assert_eq!(
        error.to_string(),
        "Slack: the vendor did not take the credential, or it may not post there (200): missing_scope, needing chat:write"
    );
    let bare = Error::of(Kind::Refused, Vendor::Discord);
    assert_eq!(bare.message(), None);
    assert_eq!(bare.needed(), None);
}

#[test]
fn an_error_is_a_message_whose_parts_hold_the_vendor_s_code_apart() {
    let error = Error::of(Kind::RateLimited, Vendor::Discord).answered(
        429,
        Some("slow_down"),
        Some(Duration::from_millis(1_500)),
        Some(Quoted::new("a stranger's words")),
    );
    assert_eq!(
        Says::said(&error).json(),
        concat!(
            r#"{"id":"chat.part.wait","arguments":{"what":{"id":"chat.part.code","#,
            r#""arguments":{"what":{"id":"http.answer.status","arguments":{"fault":"#,
            r#"{"id":"chat.part.vendor","arguments":{"vendor":"Discord","#,
            r#""what":{"id":"chat.reason.rate_limited","arguments":{}}}},"status":429}},"#,
            r#""code":null}},"seconds":"1.5"}}"#
        )
    );
    let whole = Error::new(Kind::Down).answered(503, None, Some(Duration::from_secs(30)), None);
    assert_eq!(
        whole.to_string(),
        "the vendor failed on its side (503), and asked to wait 30 s"
    );
    let id = |error: &Error| Says::said(error).id().to_owned();
    for (kind, part) in [
        (Kind::TooManyMentions, "chat.part.mentions"),
        (Kind::TooManyParts, "chat.part.messages"),
        (Kind::TooManyButtons, "chat.part.buttons"),
        (Kind::BadReason, "chat.part.sizes"),
    ] {
        assert_eq!(id(&Error::new(kind).sized(2, 1)), part);
    }
    // A receiver of the reader's own has no name to be shown as it is.
    let hook = Error::of(Kind::Gone, Vendor::Webhook);
    assert_eq!(id(&hook), "chat.part.webhook");
    assert_eq!(
        hook.to_string(),
        "a webhook: the webhook or the channel is gone"
    );
    let needing = Error::new(Kind::AuthFailed).worded(None, Some("chat:write".to_owned()));
    assert_eq!(id(&needing), "chat.part.needed");
    assert!(needing.to_string().ends_with(", needing chat:write"));
}
