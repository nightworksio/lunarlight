//! `lunarlight_mail`'s readers of an address, a mailbox and a message id
//! never stop the process, and what each reads it writes so that it reads
//! again as itself. A mailbox read is written in a header field of lines
//! that end only where a line ends, none longer than RFC 5322 allows.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_mail::{
    Address, MOST_ADDRESS, Mailbox, MessageId, address_field, unstructured_field,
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
});
