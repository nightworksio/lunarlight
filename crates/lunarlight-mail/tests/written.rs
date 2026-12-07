//! What every message the writer writes holds, whatever text it is given:
//! it reads back, through a reader written apart from it, to exactly the
//! fields, recipients and parts that were meant, and no text adds a field,
//! a recipient or a part.

#[cfg(test)]
mod written {
    mod read;

    use self::read::{Seen, as_lines, mailboxes, read, unstructured};
    use jiff::Timestamp;
    use lunarlight_mail::{
        Address, Attachment, MOST_FILENAME, MOST_NAME, Mailbox, Message, MessageId, Recipients,
        one_line,
    };

    /// The text a message is written from.
    #[derive(Debug, Clone, Copy)]
    struct Given<'a> {
        subject: &'a str,
        text: &'a str,
        html: Option<&'a str>,
        sender: &'a str,
        recipient: &'a str,
        address: &'a str,
        replying: bool,
        utf8: bool,
    }

    const HIDDEN: &str = "hidden@example.org";

    /// `given` written and read back, every property checked.
    fn judge(given: &Given<'_>) {
        let from = named(given.sender, "sender@example.org");
        let reply_to = named(given.recipient, "replies@example.org");
        let named_to = named(given.recipient, "named@example.org");
        let cc = Mailbox::parse("copied@example.org").unwrap();
        let bcc = Mailbox::parse(HIDDEN).unwrap();
        let mut to = address(given.address, given.utf8);
        if [&named_to, &cc, &bcc]
            .iter()
            .any(|other| other.address().same(&to))
        {
            to = fallback();
        }
        let to = Mailbox::new(None, to).unwrap();
        let recipients = Recipients::new(
            vec![to.clone(), named_to.clone()],
            vec![cc.clone()],
            vec![bcc.clone()],
        )
        .unwrap();
        let root = MessageId::new("a5a5", "example.org").unwrap();
        let id = MessageId::new("a5a5.1", "example.org").unwrap();
        let mut message = Message::new(
            from.clone(),
            recipients,
            if given.replying {
                id.clone()
            } else {
                root.clone()
            },
            Timestamp::from_second(1_795_853_051).unwrap(),
        )
        .reply_to(reply_to.clone())
        .subject(given.subject)
        .text(given.text)
        .field("Auto-Submitted", "auto-generated")
        .unwrap();
        if let Some(html) = given.html {
            message = message.html(html);
        }
        if given.replying {
            message = message.in_reply_to(root.clone(), vec![]);
        }
        let written = message.written(usize::MAX).unwrap();
        let read = read(written.text(), given.utf8);

        let subject = one_line(given.subject);
        let mut names = vec!["Date", "From", "Reply-To", "To", "Cc"];
        if !subject.is_empty() {
            names.push("Subject");
        }
        names.push("Message-ID");
        if given.replying {
            names.extend(["In-Reply-To", "References"]);
        }
        names.extend(["Auto-Submitted", "MIME-Version", "Content-Type"]);
        if given.html.is_none() {
            names.push("Content-Transfer-Encoding");
        }
        assert_eq!(read.names(), names);

        if !subject.is_empty() {
            assert_eq!(unstructured(read.value("Subject")), subject);
        }
        assert_eq!(mailboxes(read.value("From")), [seen(&from)]);
        assert_eq!(mailboxes(read.value("Reply-To")), [seen(&reply_to)]);
        assert_eq!(mailboxes(read.value("To")), [seen(&to), seen(&named_to)]);
        assert_eq!(mailboxes(read.value("Cc")), [seen(&cc)]);
        assert!(
            !written.text().contains(HIDDEN),
            "a blind copy stands in no field"
        );
        assert_eq!(written.envelope().from(), from.address());
        assert_eq!(
            written.envelope().to(),
            [
                to.address(),
                named_to.address(),
                cc.address(),
                bcc.address()
            ]
            .map(Clone::clone)
        );
        if given.replying {
            assert_eq!(read.value("Message-ID"), id.to_string());
            assert_eq!(read.value("In-Reply-To"), root.to_string());
            assert_eq!(read.value("References"), root.to_string());
        } else {
            assert_eq!(read.value("Message-ID"), root.to_string());
        }
        assert_eq!(read.value("Auto-Submitted"), "auto-generated");

        let mut parts = vec![("text/plain".to_owned(), as_lines(given.text))];
        if let Some(html) = given.html {
            parts.push(("text/html".to_owned(), as_lines(html)));
        }
        assert_eq!(read.parts, parts);
    }

    /// The address `text` writes where it is taken, beyond ASCII where `utf8`
    /// says so, checked to hold nothing but what an address may; another
    /// address where it is refused.
    fn address(text: &str, utf8: bool) -> Address {
        let parsed = if utf8 {
            Address::parse_utf8(text)
        } else {
            Address::parse(text)
        };
        match parsed {
            Ok(address) => {
                assert_eq!(address.to_string(), text);
                assert!(text.chars().all(|character| {
                    character.is_ascii_alphanumeric()
                        || "!#$%&'*+-/=?^_`{|}~.@".contains(character)
                        || (utf8
                            && !character.is_ascii()
                            && !character.is_control()
                            && !character.is_whitespace())
                }));
                assert_eq!(address.is_ascii(), text.is_ascii());
                assert_eq!(text.matches('@').count(), 1);
                address
            }
            Err(_) => fallback(),
        }
    }

    fn fallback() -> Address {
        Address::parse("to@example.org").unwrap()
    }

    /// `address` shown as `name` where the name is taken, else unnamed, the
    /// name checked to be refused only where it holds what a name may not.
    fn named(name: &str, address: &str) -> Mailbox {
        let address = Address::parse(address).unwrap();
        if let Ok(mailbox) = Mailbox::new(Some(name), address.clone()) {
            return mailbox;
        }
        let name = name.trim();
        assert!(
            name.len() > MOST_NAME
                || name.chars().any(|character| character.is_control()
                    || matches!(character, '\u{2028}' | '\u{2029}' | '"' | '\\' | '<' | '>')),
            "a name is refused only for what it holds"
        );
        Mailbox::new(None, address).unwrap()
    }

    fn seen(mailbox: &Mailbox) -> Seen {
        (
            mailbox.name().map(str::to_owned),
            mailbox.address().to_string(),
        )
    }

    /// What an attacker puts in a text to add a field, a recipient or a part:
    /// line breaks of every kind, a fold, an encoded line break, a blank line,
    /// the message's own boundary, and the end of `DATA`.
    const ATTACKS: &[&str] = &[
        "x\r\nBcc: victim@example.org",
        "x\nBcc: victim@example.org",
        "x\rBcc: victim@example.org",
        "x\r\n Bcc: victim@example.org",
        "x\r\n\tBcc: victim@example.org",
        "x\r\n\r\nBcc: victim@example.org",
        "x\u{85}Bcc: victim@example.org",
        "x\u{2028}Bcc: victim@example.org",
        "x\u{0}\r\nBcc: victim@example.org",
        "=?UTF-8?Q?x=0D=0ABcc:_victim@example.org?=",
        "=?UTF-8?B?eA0KQmNjOiB2aWN0aW1AZXhhbXBsZS5vcmc=?=",
        "x\r\nTo: victim@example.org, <victim@example.org>",
        "x\r\nContent-Type: text/html\r\n\r\n<script>",
        "\r\n--=_alternative\r\nContent-Type: text/html; charset=utf-8\r\n\r\n<p>added</p>\r\n--=_alternative--\r\n",
        "--=_alternative--",
        "\r\n.\r\nMAIL FROM:<victim@example.org>\r\n",
    ];

    #[test]
    fn no_text_adds_a_field_a_recipient_or_a_part_through_the_subject_a_body_or_a_name() {
        for attack in ATTACKS {
            for html in [None, Some(*attack)] {
                for (replying, utf8) in [(false, false), (true, false), (false, true), (true, true)]
                {
                    for address in ["to@example.org", "jörg@example.org", attack] {
                        judge(&Given {
                            subject: attack,
                            text: attack,
                            html,
                            sender: attack,
                            recipient: "Watchers",
                            address,
                            replying,
                            utf8,
                        });
                    }
                }
            }
        }
    }

    #[test]
    fn a_name_that_looks_like_an_encoded_line_break_is_shown_as_it_is_written() {
        judge(&Given {
            subject: "S",
            text: "B",
            html: None,
            sender: "=?UTF-8?Q?x=0D=0ABcc:_victim@example.org?=",
            recipient: "\"Quoted\" <victim@example.org>, Second",
            address: "to@example.org",
            replying: false,
            utf8: false,
        });
    }

    /// Text weighted toward what breaks a message, put together from `seed`:
    /// line breaks, folding whitespace, quotes, brackets, the encoded-word and
    /// quoted-printable delimiters, the boundary's characters, long runs and
    /// characters beyond ASCII.
    fn text(seed: &mut u64) -> String {
        const PIECES: &[&str] = &[
            "\r\n",
            "\r",
            "\n",
            " ",
            "\t",
            "=?",
            "?=",
            "=_",
            "--",
            "\"",
            "<>,@",
            "é🚀",
            ".",
            "release",
            "x",
            "\u{200b}",
            "\u{0}",
            "\u{85}",
            "日本語",
        ];
        let mut next = || {
            *seed = seed
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            usize::try_from(*seed >> 33).unwrap()
        };
        let count = next() % 40;
        let mut text = String::new();
        for _ in 0..count {
            let piece = PIECES[next() % PIECES.len()];
            let times = if next() % 8 == 0 { 30 } else { 1 };
            text.push_str(&piece.repeat(times));
        }
        text
    }

    #[test]
    fn any_text_reads_back_as_written_and_adds_no_field_recipient_or_part() {
        let mut seed = 0x5eed_u64;
        for round in 0..2_000 {
            let subject = text(&mut seed);
            let body = text(&mut seed);
            let html = text(&mut seed);
            let sender = text(&mut seed);
            let recipient = text(&mut seed);
            let address = format!("{}@example.org", text(&mut seed).replace(['@', ' '], ""));
            judge(&Given {
                subject: &subject,
                text: &body,
                html: (round % 2 == 0).then_some(html.as_str()),
                sender: &sender,
                recipient: &recipient,
                address: &address,
                replying: round % 3 == 0,
                utf8: round % 5 < 2,
            });
        }
    }

    /// A message carrying a file named `filename`, holding `content`, read
    /// back to exactly its text and that file, where the name is taken; the
    /// name checked to be refused only where it holds what a name may not.
    fn judge_attached(filename: &str, text: &str, html: Option<&str>, content: &[u8]) {
        let Ok(attachment) = Attachment::new(filename, "Application/PDF", content.to_vec()) else {
            assert!(
                filename.is_empty()
                    || filename == "."
                    || filename == ".."
                    || filename.len() > MOST_FILENAME
                    || filename.chars().any(|character| {
                        character.is_control()
                            || matches!(
                                character,
                                '\u{2028}'
                                    | '\u{2029}'
                                    | '"'
                                    | '/'
                                    | '\\'
                                    | '\u{ad}'
                                    | '\u{61c}'
                                    | '\u{180e}'
                                    | '\u{200b}'..='\u{200f}'
                                    | '\u{202a}'..='\u{202e}'
                                    | '\u{2060}'..='\u{206f}'
                                    | '\u{feff}'
                                    | '\u{fff9}'..='\u{fffb}'
                                    | '\u{e0000}'..='\u{e007f}'
                            )
                    }),
                "a name is refused only for what it holds: {filename:?}"
            );
            return;
        };
        let mut message = Message::new(
            Mailbox::parse("sender@example.org").unwrap(),
            Recipients::new(
                vec![Mailbox::parse("to@example.org").unwrap()],
                vec![],
                vec![],
            )
            .unwrap(),
            MessageId::new("a5a5", "example.org").unwrap(),
            Timestamp::from_second(1_795_853_051).unwrap(),
        )
        .text(text)
        .attach(attachment.clone())
        .unwrap()
        .attach(Attachment::new("second.txt", "text/plain", b"2".to_vec()).unwrap())
        .unwrap();
        let logo = Attachment::new("logo.png", "image/png", content.to_vec())
            .unwrap()
            .inline("logo@example.org")
            .unwrap();
        if let Some(html) = html {
            message = message.html(html).attach(logo).unwrap();
        }
        let written = message.written(usize::MAX).unwrap();
        let read = read(written.text(), false);
        let mut parts = vec![("text/plain".to_owned(), as_lines(text))];
        if let Some(html) = html {
            parts.push(("text/html".to_owned(), as_lines(html)));
            assert_eq!(
                read.inline,
                [(
                    "image/png".to_owned(),
                    "logo.png".to_owned(),
                    "logo@example.org".to_owned(),
                    content.to_vec()
                )]
            );
        } else {
            assert_eq!(read.inline, []);
        }
        assert_eq!(read.parts, parts);
        assert_eq!(
            read.attachments,
            [
                (
                    "application/pdf".to_owned(),
                    filename.to_owned(),
                    content.to_vec()
                ),
                (
                    "text/plain".to_owned(),
                    "second.txt".to_owned(),
                    b"2".to_vec()
                ),
            ]
        );
    }

    #[test]
    fn no_name_of_a_file_adds_a_field_or_a_part_and_each_reads_back_as_itself() {
        for attack in ATTACKS {
            for html in [None, Some(*attack)] {
                judge_attached(attack, attack, html, attack.as_bytes());
            }
        }
        for name in [
            "--=_mixed",
            "--=_mixed--",
            "=_alternative",
            "--=_related",
            "a\u{202e}gpj.exe",
            "../../etc/passwd",
            "..",
            "日本語のファイル🚀.txt",
            &"ü".repeat(127),
            &"x".repeat(MOST_FILENAME),
        ] {
            judge_attached(name, "--=_mixed\r\n", None, b"--=_mixed--\r\n");
        }
    }

    #[test]
    fn any_name_of_a_file_reads_back_as_itself() {
        let mut seed = 0xf11e_u64;
        for round in 0..2_000 {
            let name = text(&mut seed);
            let body = text(&mut seed);
            let content = text(&mut seed);
            let html = text(&mut seed);
            judge_attached(
                &name,
                &body,
                (round % 2 == 0).then_some(html.as_str()),
                content.as_bytes(),
            );
        }
    }

    mod inline {
        use super::read::read;
        use jiff::Timestamp;
        use lunarlight_mail::{Attachment, Kind, Mailbox, Message, MessageId, Recipients};

        /// Every content id is refused or written as one id that reads back as
        /// itself, and none adds a field or a part.
        fn judge(id: &str) {
            let attachment = Attachment::new("logo.png", "image/png", b"x".to_vec()).unwrap();
            let inline = match attachment.inline(id) {
                Ok(inline) => inline,
                Err(error) => {
                    assert_eq!(error.reason(), Kind::BadContentId, "{id:?}");
                    assert!(
                        MessageId::parse(id).is_err(),
                        "an id a message is known by is a content id: {id:?}"
                    );
                    return;
                }
            };
            let expected = MessageId::parse(id).unwrap();
            assert_eq!(inline.content_id(), Some(expected.as_str()));
            let written = Message::new(
                Mailbox::parse("sender@example.org").unwrap(),
                Recipients::new(
                    vec![Mailbox::parse("to@example.org").unwrap()],
                    vec![],
                    vec![],
                )
                .unwrap(),
                MessageId::new("a5a5", "example.org").unwrap(),
                Timestamp::from_second(1_795_853_051).unwrap(),
            )
            .html(&format!("<img src=\"{}\">", inline.url().unwrap()))
            .attach(inline)
            .unwrap()
            .written(usize::MAX)
            .unwrap();
            let read = read(written.text(), false);
            assert_eq!(read.inline.len(), 1);
            assert_eq!(read.inline[0].2, expected.as_str());
        }

        /// What a content id is made of: what one holds, and what would end
        /// it, a line or a part.
        const ALPHABET: &[char] = &[
            'a', 'b', '.', '@', '-', '<', '>', ' ', '\r', '\n', '=', '_', '%', '"', '[', ']', 'ü',
        ];

        #[test]
        fn every_content_id_is_refused_or_reads_back_as_itself() {
            for id in [
                "logo@example.org",
                "<logo@example.org>",
                "a%b/c?d#e@example.org",
                "logo@example.org\r\nContent-ID: <x@example.org>",
                "logo@example.org>\r\n\r\n--=_related--",
                "--=_related@example.org",
                "=_alternative@example.org",
                "<logo@example.org> <other@example.org>",
                "lo go@example.org",
                "logo@[192.0.2.1]",
                "",
            ] {
                judge(id);
            }
            let mut seed = 0x1d_u64;
            let mut next = || {
                seed = seed
                    .wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1_442_695_040_888_963_407);
                usize::try_from(seed >> 58).unwrap()
            };
            for _ in 0..2_000 {
                let mut id = String::new();
                for _ in 0..next() % 24 {
                    let pick = next();
                    id.push(ALPHABET[pick % ALPHABET.len()]);
                }
                judge(&id);
            }
        }
    }
}
