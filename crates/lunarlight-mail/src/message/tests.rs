use super::*;

fn mailbox(text: &str) -> Mailbox {
    Mailbox::parse(text).unwrap()
}

fn at(second: i64) -> Timestamp {
    Timestamp::from_second(second).unwrap()
}

const NOON: i64 = 1_795_853_051;

fn id(left: &str) -> MessageId {
    MessageId::new(left, "example.org").unwrap()
}

fn one_to(to: &str) -> Recipients {
    Recipients::new(vec![mailbox(to)], vec![], vec![]).unwrap()
}

fn message() -> Message {
    Message::new(
        mailbox("Releases <releases@example.org>"),
        one_to("ops@example.org"),
        id("0f0f0f0f"),
        at(NOON),
    )
}

#[test]
fn a_reply_is_written_with_its_alternatives_and_threading_fields_and_no_blind_copy() {
    let recipients = Recipients::new(
        vec![
            mailbox("Release watchers <watchers@example.org>"),
            mailbox("ops@example.org"),
        ],
        vec![mailbox("Ünïcode Team <team@example.org>")],
        vec![mailbox("Hidden <hidden@example.org>")],
    )
    .unwrap();
    let written = Message::new(
        mailbox("Releases <releases@example.org>"),
        recipients,
        id("0f0f0f0f.2"),
        at(NOON),
    )
    .reply_to(mailbox("Maintainers <maintainers@example.org>"))
    .subject("Version 1.2.0 is out")
    .text("Line one\nLine two")
    .html("<p>Line one</p>")
    .in_reply_to(id("0f0f0f0f.1"), vec![id("0f0f0f0f")])
    .field("Auto-Submitted", "auto-generated")
    .unwrap()
    .written(256 * 1024)
    .unwrap();
    assert_eq!(
        written.text(),
        "Date: Sat, 28 Nov 2026 08:04:11 +0000\r\n\
         From: \"Releases\" <releases@example.org>\r\n\
         Reply-To: \"Maintainers\" <maintainers@example.org>\r\n\
         To: \"Release watchers\" <watchers@example.org>, <ops@example.org>\r\n\
         Cc: =?UTF-8?Q?=C3=9Cn=C3=AFcode_Team?= <team@example.org>\r\n\
         Subject: Version 1.2.0 is out\r\n\
         Message-ID: <0f0f0f0f.2@example.org>\r\n\
         In-Reply-To: <0f0f0f0f.1@example.org>\r\n\
         References: <0f0f0f0f@example.org> <0f0f0f0f.1@example.org>\r\n\
         Auto-Submitted: auto-generated\r\n\
         MIME-Version: 1.0\r\n\
         Content-Type: multipart/alternative; boundary=\"=_alternative\"\r\n\
         \r\n\
         --=_alternative\r\n\
         Content-Type: text/plain; charset=utf-8\r\n\
         Content-Transfer-Encoding: quoted-printable\r\n\
         \r\n\
         Line one\r\n\
         Line two\r\n\
         \r\n\
         --=_alternative\r\n\
         Content-Type: text/html; charset=utf-8\r\n\
         Content-Transfer-Encoding: quoted-printable\r\n\
         \r\n\
         <p>Line one</p>\r\n\
         \r\n\
         --=_alternative--\r\n"
    );
    let envelope = written.envelope();
    assert_eq!(envelope.from().to_string(), "releases@example.org");
    let to: Vec<String> = envelope.to().iter().map(ToString::to_string).collect();
    assert_eq!(
        to,
        [
            "watchers@example.org",
            "ops@example.org",
            "team@example.org",
            "hidden@example.org"
        ]
    );
    assert!(!envelope.needs_utf8());
}

#[test]
fn a_message_without_html_is_one_plain_part_and_names_only_the_fields_it_fills() {
    let hidden = Recipients::new(vec![], vec![], vec![mailbox("hidden@example.org")]).unwrap();
    let written = Message::new(
        mailbox("releases@example.org"),
        hidden.clone(),
        id("a"),
        at(NOON),
    )
    .text("Body")
    .written(usize::MAX)
    .unwrap();
    assert_eq!(
        written.text(),
        "Date: Sat, 28 Nov 2026 08:04:11 +0000\r\n\
         From: <releases@example.org>\r\n\
         Message-ID: <a@example.org>\r\n\
         MIME-Version: 1.0\r\n\
         Content-Type: text/plain; charset=utf-8\r\n\
         Content-Transfer-Encoding: quoted-printable\r\n\
         \r\n\
         Body\r\n"
    );
    assert_eq!(written.envelope().to().len(), 1);
    let blind = Message::new(mailbox("releases@example.org"), hidden, id("a"), at(NOON))
        .bcc_written()
        .written(usize::MAX)
        .unwrap();
    assert!(blind.text().contains("\r\nBcc: <hidden@example.org>\r\n"));
    let (text, envelope) = blind.into_parts();
    assert!(text.ends_with("\r\n\r\n\r\n"), "{text:?}");
    assert_eq!(envelope.to()[0].to_string(), "hidden@example.org");
}

#[test]
fn a_message_is_dated_in_utc_with_a_two_digit_day() {
    assert_eq!(date(at(1_796_083_200)), "Tue, 01 Dec 2026 00:00:00 +0000");
    assert_eq!(date(at(880_127_706)), "Fri, 21 Nov 1997 15:55:06 +0000");
}

#[test]
fn a_message_longer_than_its_bound_is_refused_by_its_length_alone() {
    let message = message().text("Body");
    let length = message.written(usize::MAX).unwrap().text().len();
    assert_eq!(message.written(length).unwrap().text().len(), length);
    let refused = message.written(length - 1).unwrap_err();
    assert_eq!(refused.reason(), Kind::TooLarge);
    assert_eq!(refused.sizes(), Some((length, length - 1)));
}

#[test]
fn recipients_name_at_least_one_and_at_most_a_hundred_addresses_each_once() {
    let many = |count: usize| -> Vec<Mailbox> {
        (0..count)
            .map(|n| mailbox(&format!("r{n}@example.org")))
            .collect()
    };
    let refused = |result: Result<Recipients, Error>| result.unwrap_err().reason();
    assert_eq!(
        refused(Recipients::new(vec![], vec![], vec![])),
        Kind::NoRecipient
    );
    let most = Recipients::new(
        many(MOST_RECIPIENTS - 2),
        vec![],
        vec![mailbox("x@example.org"), mailbox("y@example.org")],
    )
    .unwrap();
    assert_eq!(most.envelope().count(), MOST_RECIPIENTS);
    assert_eq!(
        most.bcc(),
        [mailbox("x@example.org"), mailbox("y@example.org")]
    );
    assert_eq!(
        refused(Recipients::new(
            many(MOST_RECIPIENTS),
            vec![],
            vec![mailbox("x@example.org")]
        )),
        Kind::TooManyRecipients
    );
    assert_eq!(
        refused(Recipients::new(
            vec![mailbox("A <a@Example.org>")],
            vec![],
            vec![mailbox("a@example.ORG")]
        )),
        Kind::RepeatedRecipient
    );
    assert_eq!(
        refused(Recipients::new(
            vec![],
            vec![mailbox("a@example.org"), mailbox("a@example.org")],
            vec![]
        )),
        Kind::RepeatedRecipient
    );
    let cased = Recipients::new(
        vec![mailbox("A@example.org")],
        vec![mailbox("a@example.org")],
        vec![],
    )
    .unwrap();
    assert_eq!(cased.to(), [mailbox("A@example.org")]);
    assert_eq!(cased.cc(), [mailbox("a@example.org")]);
    assert_eq!(cased.bcc(), &[] as &[Mailbox]);
}

#[test]
fn a_recipient_is_named_by_its_place_in_its_list() {
    let recipients = Recipients::new(
        vec![mailbox("a@example.org")],
        vec![mailbox("b@example.org"), mailbox("c@example.org")],
        vec![mailbox("d@example.org")],
    )
    .unwrap();
    let places: Vec<String> = recipients
        .positioned()
        .map(|(position, _)| position.to_string())
        .collect();
    assert_eq!(places, ["to[0]", "cc[0]", "cc[1]", "bcc[0]"]);
    let place = recipients.position(2).unwrap();
    assert_eq!((place.list(), place.at()), (List::Cc, 1));
    let last = recipients.position(3).unwrap();
    assert_eq!((last.list(), last.at()), (List::Bcc, 0));
    assert_eq!(place.list().name(), "cc");
    assert_eq!(recipients.position(4), None);
}

#[test]
fn an_envelope_is_held_to_the_same_rules_and_says_whether_it_needs_smtputf8() {
    let from = Address::parse("a@example.org").unwrap();
    let to = |text: &str| Address::parse_utf8(text).unwrap();
    assert_eq!(
        Envelope::new(from.clone(), vec![]).unwrap_err().reason(),
        Kind::NoRecipient
    );
    assert_eq!(
        Envelope::new(from.clone(), vec![to("b@example.org"), to("b@EXAMPLE.org")])
            .unwrap_err()
            .reason(),
        Kind::RepeatedRecipient
    );
    assert!(
        Envelope::new(from.clone(), vec![to("jörg@example.org")])
            .unwrap()
            .needs_utf8()
    );
    assert!(
        Envelope::new(
            Address::parse_utf8("jörg@example.org").unwrap(),
            vec![to("b@example.org")]
        )
        .unwrap()
        .needs_utf8()
    );
    assert!(
        !Envelope::new(from, vec![to("b@example.org")])
            .unwrap()
            .needs_utf8()
    );
}

#[test]
fn a_message_id_is_a_dot_atom_at_a_host_name_with_its_brackets_or_without() {
    let id = MessageId::parse("<abcd.2@lists.example.org>").unwrap();
    assert_eq!(id.as_str(), "abcd.2@lists.example.org");
    assert_eq!(id.to_string(), "<abcd.2@lists.example.org>");
    assert_eq!(
        MessageId::parse("abcd@example.org").unwrap(),
        MessageId::new("abcd", "example.org").unwrap()
    );
    for text in [
        "",
        "<>",
        "no-at",
        "a b@example.org",
        "a@exa mple.org",
        "<a@example.org>>",
        "a@example.org\r\nBcc: v@example.org",
        "\"q\"@example.org",
        "jö@example.org",
    ] {
        assert_eq!(
            MessageId::parse(text).unwrap_err().reason(),
            Kind::BadMessageId,
            "{text:?}"
        );
    }
    let longest = "l".repeat(MOST_MESSAGE_ID - "@example.org".len());
    assert!(MessageId::new(&longest, "example.org").is_ok());
    assert_eq!(
        MessageId::new(&format!("{longest}l"), "example.org")
            .unwrap_err()
            .reason(),
        Kind::BadMessageId
    );
}

#[test]
fn a_field_of_the_caller_s_is_written_once_after_the_message_s_own() {
    let message = message()
        .field("List-Id", "Releases <releases.example.org>")
        .unwrap()
        .field("X-Long", &"word ".repeat(30))
        .unwrap();
    let written = message.written(usize::MAX).unwrap();
    assert!(
        written
            .text()
            .contains("\r\nList-Id: Releases <releases.example.org>\r\nX-Long: word word")
    );
    for name in [
        "Subject",
        "subject",
        "TO",
        "Bcc",
        "Date",
        "From",
        "Message-ID",
        "MIME-Version",
        "Content-Type",
        "content-disposition",
        "Reply-To",
        "References",
        "In-Reply-To",
        "Sender",
        "Cc",
        "list-id",
    ] {
        assert_eq!(
            message.clone().field(name, "x").unwrap_err().reason(),
            Kind::ReservedField,
            "{name}"
        );
    }
    assert_eq!(
        message.field("Bad Name", "x").unwrap_err().reason(),
        Kind::BadFieldName
    );
    let short = Message::new(
        mailbox("a@example.org"),
        one_to("b@example.org"),
        id("x"),
        at(0),
    )
    .field("X-Ab", "line\r\nBcc: v@example.org")
    .unwrap()
    .written(usize::MAX)
    .unwrap();
    assert!(
        short
            .text()
            .contains("\r\nX-Ab: line Bcc: v@example.org\r\n")
    );
}

#[test]
fn a_subject_is_one_line_with_no_control_character() {
    for (title, line) in [
        ("  version  1.2\t\tout  ", "version 1.2 out"),
        ("a\r\nBcc: v@example.org", "a Bcc: v@example.org"),
        ("bell\u{7}ed\u{0} \u{1b}[31m", "belled [31m"),
        ("next\u{85}line\u{2028}sep", "next line sep"),
        ("\u{7f}\u{9b}", ""),
        ("", ""),
    ] {
        assert_eq!(one_line(title), line, "{title:?}");
    }
    let written = message()
        .subject("a\r\nBcc: v@example.org")
        .written(usize::MAX)
        .unwrap();
    assert!(
        written
            .text()
            .contains("\r\nSubject: a Bcc: v@example.org\r\n")
    );
    let empty = message().subject(" \r\n ").written(usize::MAX).unwrap();
    assert!(!empty.text().contains("Subject"));
}

fn text_file(name: &str, content: &str) -> Attachment {
    Attachment::new(name, "text/plain", content.as_bytes().to_vec()).unwrap()
}

#[test]
fn attachments_are_written_after_the_text_in_a_mixed_part() {
    let written = message()
        .text("Hi")
        .attach(text_file("a.txt", "Hello"))
        .unwrap()
        .written(256 * 1024)
        .unwrap();
    assert_eq!(
        written.text(),
        "Date: Sat, 28 Nov 2026 08:04:11 +0000\r\n\
         From: \"Releases\" <releases@example.org>\r\n\
         To: <ops@example.org>\r\n\
         Message-ID: <0f0f0f0f@example.org>\r\n\
         MIME-Version: 1.0\r\n\
         Content-Type: multipart/mixed; boundary=\"=_mixed\"\r\n\
         \r\n\
         --=_mixed\r\n\
         Content-Type: text/plain; charset=utf-8\r\n\
         Content-Transfer-Encoding: quoted-printable\r\n\
         \r\n\
         Hi\r\n\
         \r\n\
         --=_mixed\r\n\
         Content-Type: text/plain; name=\"a.txt\"\r\n\
         Content-Disposition: attachment; filename=\"a.txt\"\r\n\
         Content-Transfer-Encoding: base64\r\n\
         \r\n\
         SGVsbG8=\r\n\
         \r\n\
         --=_mixed--\r\n"
    );
}

#[test]
fn alternatives_stand_whole_as_the_first_part_of_a_mixed_one() {
    let written = message()
        .text("Hi")
        .html("<p>Hi</p>")
        .attach(text_file("a.txt", "A"))
        .unwrap()
        .attach(text_file("b.txt", "B"))
        .unwrap()
        .written(usize::MAX)
        .unwrap();
    let (_, body) = written
        .text()
        .split_once("Content-Type: multipart/mixed; boundary=\"=_mixed\"\r\n\r\n")
        .unwrap();
    let parts: Vec<&str> = body
        .strip_prefix("--=_mixed\r\n")
        .and_then(|body| body.strip_suffix("\r\n--=_mixed--\r\n"))
        .unwrap()
        .split("\r\n--=_mixed\r\n")
        .collect();
    assert_eq!(parts.len(), 3);
    assert!(
        parts[0].starts_with("Content-Type: multipart/alternative; boundary=\"=_alternative\"")
    );
    assert!(parts[0].ends_with("--=_alternative--\r\n"));
    assert!(parts[1].contains("filename=\"a.txt\""));
    assert!(parts[2].ends_with("\r\n\r\nQg==\r\n"));
}

#[test]
fn a_message_with_attachments_is_held_to_its_bound_before_it_is_encoded() {
    let message = message()
        .attach(Attachment::new("big.bin", "application/octet-stream", vec![0; 10_000]).unwrap())
        .unwrap();
    let length = message.written(usize::MAX).unwrap().text().len();
    assert_eq!(message.written(length).unwrap().text().len(), length);
    let error = message.written(length - 1).unwrap_err();
    assert_eq!(error.reason(), Kind::TooLarge);
    assert_eq!(error.sizes(), Some((length, length - 1)));
}

#[test]
fn a_message_carries_at_most_its_attachments() {
    let mut message = message();
    for at in 0..MOST_ATTACHMENTS {
        message = message.attach(text_file(&format!("{at}.txt"), "")).unwrap();
    }
    assert_eq!(
        message
            .attach(text_file("one-more.txt", ""))
            .unwrap_err()
            .reason(),
        Kind::TooManyAttachments
    );
}

fn image(name: &str, id: &str) -> Attachment {
    Attachment::new(name, "image/png", b"\x89PNG".to_vec())
        .unwrap()
        .inline(id)
        .unwrap()
}

#[test]
fn inline_parts_stand_beside_the_html_in_a_related_part_of_the_alternatives() {
    let written = message()
        .text("Hi")
        .html("<img src=\"cid:logo@example.org\">")
        .attach(image("logo.png", "logo@example.org"))
        .unwrap()
        .written(usize::MAX)
        .unwrap();
    assert_eq!(
        written.text(),
        "Date: Sat, 28 Nov 2026 08:04:11 +0000\r\n\
         From: \"Releases\" <releases@example.org>\r\n\
         To: <ops@example.org>\r\n\
         Message-ID: <0f0f0f0f@example.org>\r\n\
         MIME-Version: 1.0\r\n\
         Content-Type: multipart/alternative; boundary=\"=_alternative\"\r\n\
         \r\n\
         --=_alternative\r\n\
         Content-Type: text/plain; charset=utf-8\r\n\
         Content-Transfer-Encoding: quoted-printable\r\n\
         \r\n\
         Hi\r\n\
         \r\n\
         --=_alternative\r\n\
         Content-Type: multipart/related; type=\"text/html\"; boundary=\"=_related\"\r\n\
         \r\n\
         --=_related\r\n\
         Content-Type: text/html; charset=utf-8\r\n\
         Content-Transfer-Encoding: quoted-printable\r\n\
         \r\n\
         <img src=3D\"cid:logo@example.org\">\r\n\
         \r\n\
         --=_related\r\n\
         Content-Type: image/png; name=\"logo.png\"\r\n\
         Content-Disposition: inline; filename=\"logo.png\"\r\n\
         Content-ID: <logo@example.org>\r\n\
         Content-Transfer-Encoding: base64\r\n\
         \r\n\
         iVBORw==\r\n\
         \r\n\
         --=_related--\r\n\
         \r\n\
         --=_alternative--\r\n"
    );
}

#[test]
fn inline_parts_and_attachments_each_go_where_they_are_read_in_the_order_attached() {
    let written = message()
        .text("Hi")
        .html("<p>Hi</p>")
        .attach(text_file("a.txt", "A"))
        .unwrap()
        .attach(image("one.png", "one@example.org"))
        .unwrap()
        .attach(text_file("b.txt", "B"))
        .unwrap()
        .attach(image("two.png", "two@example.org"))
        .unwrap()
        .written(usize::MAX)
        .unwrap();
    let (_, body) = written
        .text()
        .split_once("Content-Type: multipart/mixed; boundary=\"=_mixed\"\r\n\r\n")
        .unwrap();
    let parts: Vec<&str> = body
        .strip_prefix("--=_mixed\r\n")
        .and_then(|body| body.strip_suffix("\r\n--=_mixed--\r\n"))
        .unwrap()
        .split("\r\n--=_mixed\r\n")
        .collect();
    assert_eq!(parts.len(), 3);
    assert!(parts[1].contains("filename=\"a.txt\""));
    assert!(parts[2].contains("filename=\"b.txt\""));
    let related = parts[0]
        .split_once(
            "--=_alternative\r\n\
             Content-Type: multipart/related; type=\"text/html\"; boundary=\"=_related\"\r\n\r\n",
        )
        .unwrap()
        .1
        .strip_suffix("\r\n--=_alternative--\r\n")
        .unwrap();
    let inside: Vec<&str> = related
        .strip_prefix("--=_related\r\n")
        .and_then(|body| body.strip_suffix("\r\n--=_related--\r\n"))
        .unwrap()
        .split("\r\n--=_related\r\n")
        .collect();
    assert_eq!(inside.len(), 3);
    assert!(inside[0].starts_with("Content-Type: text/html; charset=utf-8\r\n"));
    assert!(inside[1].contains("Content-ID: <one@example.org>\r\n"));
    assert!(inside[2].contains("Content-ID: <two@example.org>\r\n"));
}

#[test]
fn an_inline_part_needs_html_to_show_it() {
    for message in [
        message().attach(image("logo.png", "logo@example.org")),
        message()
            .attach(text_file("a.txt", "A"))
            .and_then(|message| message.attach(image("logo.png", "logo@example.org"))),
    ] {
        assert_eq!(
            message.unwrap().written(usize::MAX).unwrap_err().reason(),
            Kind::InlineWithoutHtml
        );
    }
}

#[test]
fn no_two_inline_parts_share_a_content_id_in_any_case() {
    let carrying = message()
        .html("<p>Hi</p>")
        .attach(image("logo.png", "logo@example.org"))
        .unwrap();
    for id in ["logo@example.org", "<LOGO@Example.ORG>"] {
        assert_eq!(
            carrying
                .clone()
                .attach(image("other.png", id))
                .unwrap_err()
                .reason(),
            Kind::RepeatedContentId,
            "{id}"
        );
    }
    let two = carrying
        .attach(text_file("logo@example.org", ""))
        .unwrap()
        .attach(image("other.png", "logo.2@example.org"))
        .unwrap();
    assert!(two.written(usize::MAX).is_ok());
}

#[test]
fn inline_parts_are_counted_among_the_attachments_and_held_to_the_bound() {
    let mut carrying = message().html("<p>Hi</p>");
    for at in 0..MOST_ATTACHMENTS - 1 {
        carrying = carrying
            .attach(text_file(&format!("{at}.txt"), ""))
            .unwrap();
    }
    let full = carrying
        .attach(image("logo.png", "logo@example.org"))
        .unwrap();
    assert_eq!(
        full.clone()
            .attach(image("other.png", "other@example.org"))
            .unwrap_err()
            .reason(),
        Kind::TooManyAttachments
    );
    let big = message()
        .html("<p>Hi</p>")
        .attach(
            Attachment::new("big.png", "image/png", vec![0; 10_000])
                .unwrap()
                .inline("big@example.org")
                .unwrap(),
        )
        .unwrap();
    let length = big.written(usize::MAX).unwrap().text().len();
    assert_eq!(big.written(length).unwrap().text().len(), length);
    let error = big.written(length - 1).unwrap_err();
    assert_eq!(error.reason(), Kind::TooLarge);
    assert_eq!(error.sizes(), Some((length, length - 1)));
}

#[test]
fn a_message_prints_no_subject_body_or_field_it_says() {
    let message = message()
        .subject("Your code is hunter1")
        .text("Sign in: https://example.org/in?token=hunter2")
        .html("<a href=\"https://example.org/in?token=hunter3\">in</a>")
        .field(
            "List-Unsubscribe",
            "<https://example.org/out?token=hunter4>",
        )
        .unwrap();
    let written = message.written(1 << 20).unwrap();
    let printers: [&dyn fmt::Debug; 2] = [&message, &written];
    for one in printers {
        for shown in [format!("{one:?}"), format!("{one:#?}")] {
            assert!(!shown.contains("hunter"), "{shown}");
            assert!(!shown.contains("token"), "{shown}");
        }
    }
    let shown = format!("{message:?}");
    for part in [
        "subject_bytes: 20",
        "text_bytes: 45",
        "html_bytes: Some(53)",
        "fields: 1",
        "local: \"releases\"",
        "local: \"ops\"",
    ] {
        assert!(shown.contains(part), "{shown} lacks {part}");
    }
    let envelope = format!("{:?}", written.envelope());
    assert_eq!(
        format!("{written:?}"),
        format!(
            "Written {{ bytes: {}, envelope: {envelope} }}",
            written.text().len()
        )
    );
}
