//! `lunarlight_mail`'s readers of an address, a mailbox and a message id
//! never stop the process, and what each reads it writes so that it reads
//! again as itself. A mailbox read is written in a header field of lines
//! that end only where a line ends, none longer than RFC 5322 allows. An
//! attachment named or typed by any text is refused or written as three
//! fields of printable ASCII, folded within RFC 5322's lines, none of
//! which a reader takes for a boundary's delimiter.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_mail::{
    Address, Attachment, MOST_ADDRESS, Mailbox, MessageId, address_field, unstructured_field,
};

fuzz_target!(|data: &[u8]| {
    let Ok(text) = std::str::from_utf8(data) else {
        return;
    };
    for address in [Address::parse(text), Address::parse_utf8(text)]
        .into_iter()
        .flatten()
    {
        assert!(text.len() <= MOST_ADDRESS);
        assert_eq!(address.to_string(), text);
        assert_eq!(Address::parse_utf8(text), Ok(address.clone()));
        assert!(!text.contains(|character: char| {
            character.is_whitespace()
                || character.is_control()
                || "<>,\"()[]\\;:".contains(character)
        }));
    }
    if let Ok(id) = MessageId::parse(text) {
        assert_eq!(MessageId::parse(&id.to_string()), Ok(id));
    }
    let mailboxes: Vec<Mailbox> = [Mailbox::parse(text), Mailbox::parse_utf8(text)]
        .into_iter()
        .flatten()
        .collect();
    for mailbox in &mailboxes {
        assert_eq!(
            Mailbox::parse_utf8(&mailbox.written()).as_ref(),
            Ok(mailbox)
        );
    }
    let fields = [
        unstructured_field("Subject", text).ok(),
        address_field("To", &mailboxes).ok(),
    ];
    for field in fields.into_iter().flatten() {
        let body = field.strip_suffix("\r\n").unwrap();
        for line in body.split("\r\n") {
            assert!(line.len() <= 998, "{line}");
            assert!(!line.contains(['\r', '\n']));
        }
        assert!(body.split("\r\n").skip(1).all(|line| line.starts_with(' ')));
    }
    let attachments = [
        Attachment::new(text, "application/octet-stream", data.to_vec()),
        Attachment::new("a.bin", text, data.to_vec()),
    ];
    for attachment in attachments.into_iter().flatten() {
        let part = attachment.part();
        let (head, body) = part.split_once("\r\n\r\n").unwrap();
        let mut fields = 0;
        for line in head.split("\r\n") {
            // A line is longer than 78 bytes only where it holds one token, such as a long
            // media type and its `;`, which no fold splits; none is longer than 998.
            assert!(line.len() <= 998, "{line}");
            assert!(
                line.len() <= 78 || !line.trim_start().contains(' '),
                "{line}"
            );
            assert!(
                line.bytes().all(|byte| (b' '..=b'~').contains(&byte)),
                "{line}"
            );
            assert!(!line.starts_with("--"), "no line is a delimiter: {line}");
            if !line.starts_with(' ') {
                fields += 1;
            }
        }
        assert_eq!(fields, 3);
        assert!(body.is_empty() || body.ends_with("\r\n"));
        assert!(body.split("\r\n").all(|line| line.len() <= 76));
    }
});
