use super::*;

pub(crate) const KINDS: &[(Kind, &str)] = &[
    (Kind::Empty, "empty"),
    (Kind::Control, "control"),
    (Kind::Unaddressed, "unaddressed"),
    (Kind::BadLocal, "bad_local"),
    (Kind::BadDomain, "bad_domain"),
    (Kind::TooLong, "too_long"),
    (Kind::BadName, "bad_name"),
    (Kind::BadMessageId, "bad_message_id"),
    (Kind::NoRecipient, "no_recipient"),
    (Kind::TooManyRecipients, "too_many_recipients"),
    (Kind::RepeatedRecipient, "repeated_recipient"),
    (Kind::BadFieldName, "bad_field_name"),
    (Kind::ReservedField, "reserved_field"),
    (Kind::BadFilename, "bad_filename"),
    (Kind::BadMediaType, "bad_media_type"),
    (Kind::TooManyAttachments, "too_many_attachments"),
    (Kind::BadContentId, "bad_content_id"),
    (Kind::RepeatedContentId, "repeated_content_id"),
    (Kind::InlineWithoutHtml, "inline_without_html"),
    (Kind::TooLarge, "too_large"),
    (Kind::BareLineEnd, "bare_line_end"),
    (Kind::LineTooLong, "line_too_long"),
    (Kind::UnreadableReply, "unreadable_reply"),
    (Kind::ReplyTooLong, "reply_too_long"),
    (Kind::BadHello, "bad_hello"),
    (Kind::BadCredentials, "bad_credentials"),
    (Kind::Refused, "refused"),
    (Kind::Transient, "transient"),
    (Kind::NoStartTls, "no_starttls"),
    (Kind::Injected, "injected"),
    (Kind::OutOfTurn, "out_of_turn"),
    (Kind::NoMechanism, "no_mechanism"),
    (Kind::Cleartext, "cleartext"),
    (Kind::NoSmtpUtf8, "no_smtputf8"),
    (Kind::Unasked, "unasked"),
    (Kind::Unanswered, "unanswered"),
];

#[test]
fn every_kind_has_its_name_and_a_sentence_of_its_own() {
    let mut sentences = std::collections::BTreeSet::new();
    for &(kind, name) in KINDS {
        let error = Error::new(kind);
        assert_eq!(error.kind(), name);
        assert_eq!(error.reason(), kind);
        assert_eq!(error.transient(), kind == Kind::Transient);
        assert!(
            sentences.insert(kind.to_string()),
            "{name} says what another says"
        );
        assert_eq!(error.to_string(), kind.to_string());
        assert_eq!(
            lunarlight_said::Says::said(&kind).id(),
            format!("mail.kind.{name}")
        );
        assert_eq!(
            lunarlight_said::Says::said(&error).id(),
            lunarlight_said::Says::said(&kind).id()
        );
    }
    assert_eq!(
        Kind::BadLocal.to_string(),
        "its local part is not letters, digits and !#$%&'*+-/=?^_`{|}~ in runs joined by single dots, at most 64 bytes"
    );
    assert_eq!(
        Kind::TooManyRecipients.to_string(),
        "the message names more than the 100 recipients every mail server takes in one message"
    );
}

#[test]
fn every_stage_has_its_name() {
    for (stage, name, said) in [
        (Stage::Greeting, "greeting", "in its greeting"),
        (Stage::Hello, "hello", "in its answer to EHLO"),
        (Stage::StartTls, "starttls", "in its answer to STARTTLS"),
        (Stage::Auth, "auth", "in its answer to AUTH"),
        (Stage::Mail, "mail", "in its answer to MAIL FROM"),
        (Stage::Recipient, "recipient", "in its answer to RCPT TO"),
        (Stage::Data, "data", "in its answer to DATA"),
        (Stage::Message, "message", "in its answer to the message"),
    ] {
        assert_eq!(stage.name(), name);
        let error = Error::at(Kind::Refused, stage);
        assert_eq!(error.stage(), Some(stage));
        assert_eq!(error.to_string(), format!("the SMTP server refused {said}"));
        let place = if name == "message" { "content" } else { name };
        assert_eq!(
            lunarlight_said::Says::said(&error).json(),
            format!(
                r#"{{"id":"mail.during.{place}","arguments":{{"fault":{{"id":"mail.kind.refused","arguments":{{}}}}}}}}"#
            )
        );
    }
}

#[test]
fn a_refusal_names_its_stage_its_recipient_and_its_codes_and_a_size_its_lengths() {
    let error = Error::at(Kind::Refused, Stage::Recipient)
        .answered(550, Some("5.1.1"))
        .recipient_at(1);
    assert_eq!(error.code(), Some(550));
    assert_eq!(error.enhanced(), Some("5.1.1"));
    assert_eq!(error.recipient(), Some(1));
    assert_eq!(error.sizes(), None);
    assert_eq!(
        error.to_string(),
        "the SMTP server refused in its answer to RCPT TO, for the envelope's recipient 1 \
         counted from 0, so the message went to no one (550 5.1.1)"
    );
    let recipient = r#"{"id":"mail.more.recipient","arguments":{"fault":{"id":"mail.during.recipient","arguments":{"fault":{"id":"mail.kind.refused","arguments":{}}}},"at":1}}"#;
    assert_eq!(
        lunarlight_said::Says::said(&error).json(),
        format!(
            r#"{{"id":"mail.more.codes","arguments":{{"fault":{recipient},"code":550,"enhanced":"5.1.1"}}}}"#
        )
    );
    let bare = Error::at(Kind::Transient, Stage::Auth).answered(454, None);
    assert_eq!(bare.enhanced(), None);
    assert!(bare.transient());
    assert_eq!(
        bare.to_string(),
        "the SMTP server asked to be tried again later in its answer to AUTH (454)"
    );
    assert_eq!(lunarlight_said::Says::said(&bare).id(), "mail.more.code");
    let large = Error::too_large(120, 100);
    assert_eq!(large.sizes(), Some((120, 100)));
    assert_eq!(large.stage(), None);
    assert_eq!(large.code(), None);
    assert_eq!(large.recipient(), None);
    assert_eq!(
        large.to_string(),
        "the message is larger than it may be: it is 120 bytes, and may be 100"
    );
    assert_eq!(
        lunarlight_said::Says::said(&large).json(),
        r#"{"id":"mail.more.sizes","arguments":{"fault":{"id":"mail.kind.too_large","arguments":{}},"bytes":120,"most":100}}"#
    );
}

#[test]
fn a_connection_that_failed_says_what_was_waited_for_and_how_it_failed() {
    use lunarlight_http::UnansweredKind;
    use lunarlight_secret::SecretText;
    use lunarlight_socket::SocketError;

    let place = SecretText::plain("smtp.example.org:587");
    let silent = SocketError::new(UnansweredKind::TimedOut, &place, "no reply within 300 s");
    let error = Error::unanswered_at(Some(Stage::Mail), silent.clone(), false);
    assert_eq!(error.kind(), "unanswered");
    assert_eq!(error.unanswered(), Some(UnansweredKind::TimedOut));
    assert_eq!(error.connection(), Some(&silent));
    assert!(!error.perhaps_delivered());
    assert!(!error.transient());
    assert_eq!(
        error.to_string(),
        "the connection to the SMTP server could not be made or broke off, or the server said \
         nothing in time, waiting for its answer to MAIL FROM: smtp.example.org:587 did not \
         answer in time: no reply within 300 s"
    );
    assert_eq!(
        lunarlight_said::Says::said(&error).json(),
        r#"{"id":"mail.more.connection","arguments":{"fault":{"id":"mail.waiting.mail","arguments":{"fault":{"id":"mail.kind.unanswered","arguments":{}}}},"connection":{"id":"socket.connection.timed_out","arguments":{"place":null,"reason":null}}}}"#
    );
    let written = Error::unanswered_at(Some(Stage::Message), silent, true);
    assert!(written.perhaps_delivered());
    assert!(written.to_string().contains(
        ", waiting for the message to be written, or its answer to it, after the whole message \
         was written, so it may have been delivered: smtp.example.org:587"
    ));
    assert!(lunarlight_said::Says::said(&written).json().contains(
        r#"{"id":"mail.more.written","arguments":{"fault":{"id":"mail.waiting.content""#
    ));
    let unreached = SocketError::new(UnansweredKind::Unconnected, &place, "refused");
    let error = Error::unanswered_at(None, unreached, false);
    assert_eq!(error.stage(), None);
    assert!(
        error
            .to_string()
            .ends_with("said nothing in time: smtp.example.org:587 could not be reached: refused")
    );
    assert_eq!(Error::new(Kind::Refused).unanswered(), None);
    assert_eq!(Error::new(Kind::Refused).connection(), None);
}

#[test]
fn every_stage_names_what_was_waited_for() {
    use lunarlight_http::UnansweredKind;
    use lunarlight_secret::SecretText;
    use lunarlight_socket::SocketError;

    let place = SecretText::plain("smtp.example.org:25");
    let broken = SocketError::new(UnansweredKind::Broken, &place, "reset");
    for (stage, awaited) in [
        (Stage::Greeting, "its greeting"),
        (Stage::Hello, "its answer to EHLO"),
        (Stage::StartTls, "its answer to STARTTLS, or TLS"),
        (Stage::Auth, "its answer to AUTH"),
        (Stage::Mail, "its answer to MAIL FROM"),
        (Stage::Recipient, "its answer to RCPT TO"),
        (Stage::Data, "its answer to DATA"),
        (
            Stage::Message,
            "the message to be written, or its answer to it",
        ),
    ] {
        let error = Error::unanswered_at(Some(stage), broken.clone(), false);
        assert!(
            error
                .to_string()
                .contains(&format!(", waiting for {awaited}: ")),
            "{stage:?}"
        );
        let name = stage.name();
        let place = if name == "message" { "content" } else { name };
        let waiting = format!(r#""id":"mail.waiting.{place}""#);
        assert!(
            lunarlight_said::Says::said(&error)
                .json()
                .contains(&waiting)
        );
    }
}
