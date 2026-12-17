use lunarlight_secret::Secret;

use super::*;
use crate::testing::{a_credential, exposed};

fn read(headers: &Headers, name: &str) -> Option<String> {
    exposed(headers.get(name))
}

#[test]
fn a_header_is_found_however_its_name_is_spelled() {
    let headers = Headers::received([
        ("Content-Type", "application/json"),
        ("content-type", "text/xml"),
        ("X-Served-By", "edge"),
    ]);
    for name in ["content-type", "CONTENT-TYPE", "Content-Type"] {
        assert_eq!(read(&headers, name).as_deref(), Some("application/json"));
    }
    assert_eq!(read(&headers, "x-served-by").as_deref(), Some("edge"));
    let every: Vec<String> = headers
        .all("CONTENT-type")
        .map(|value| value.expose().to_string())
        .collect();
    assert_eq!(every, ["application/json", "text/xml"]);
}

#[test]
fn a_header_that_was_not_sent_is_absent_rather_than_empty() {
    // A lookup answering an empty value for a header that never arrived would
    // let a caller conclude the sender said something it did not.
    let headers = Headers::received([("Content-Length", "0"), ("X-Empty", "")]);
    assert_eq!(headers.get("content-type"), None);
    assert_eq!(headers.all("content-type").count(), 0);
    assert_eq!(read(&headers, "x-empty").as_deref(), Some(""));
    assert_eq!(Headers::new().get("content-type"), None);
    assert_eq!(Headers::new(), Headers::default());
}

#[test]
fn a_header_set_is_held_once_and_one_added_is_held_beside_the_others() {
    let mut headers = Headers::new();
    headers.add("accept", SecretText::plain("a"));
    headers.add("X-Kept", SecretText::plain("k"));
    headers.add("Accept", SecretText::plain("b"));
    assert_eq!(headers.to_string(), "accept: a\nX-Kept: k\nAccept: b");
    headers.set("ACCEPT", SecretText::plain("c"));
    assert_eq!(headers.to_string(), "X-Kept: k\nACCEPT: c");
}

#[test]
fn headers_are_read_in_the_order_they_were_sent() {
    let headers = Headers::received([("B", "1"), ("A", "2"), ("B", "3")]);
    let mut names = Vec::new();
    for (name, value) in &headers {
        names.push((name.as_str(), value.expose().to_string()));
    }
    let expected = [("B", "1"), ("A", "2"), ("B", "3")];
    assert_eq!(
        names,
        expected.map(|(name, value)| (name, value.to_owned()))
    );
}

#[test]
fn a_received_value_is_shown_only_where_its_header_carries_no_credential() {
    let credential = a_credential();
    let headers = Headers::received([
        ("Date", "Sun, 08 Nov 2026 22:00:00 GMT"),
        ("RETRY-AFTER", "7"),
        ("Set-Cookie", credential.as_str()),
        ("X-Named-By-Its-Sender", credential.as_str()),
    ]);
    assert_eq!(
        headers.to_string(),
        "Date: Sun, 08 Nov 2026 22:00:00 GMT\nRETRY-AFTER: 7\n\
         Set-Cookie: [REDACTED]\nX-Named-By-Its-Sender: [REDACTED]"
    );
    assert_eq!(
        format!("{headers:?}"),
        r#"{"Date": "Sun, 08 Nov 2026 22:00:00 GMT", "RETRY-AFTER": "7", "Set-Cookie": "[REDACTED]", "X-Named-By-Its-Sender": "[REDACTED]"}"#
    );
    assert_eq!(read(&headers, "set-cookie"), Some(credential));
}

#[test]
fn a_header_that_cannot_be_written_as_one_is_not_held_and_says_why_without_itself() {
    let credential = a_credential();
    let refused = |name: &str, value: &str| {
        let mut headers = Headers::new();
        headers.add(name, SecretText::secret(Secret::new(value.to_owned())));
        assert_eq!(headers.iter().count(), 0, "{name:?}: {value:?}");
        let why = headers.unsendable().unwrap();
        assert!(!why.to_string().contains(&credential), "{why}");
        (why.kind(), why.at())
    };
    let line = format!("{credential}\r\nX-Admin: 1");
    assert_eq!(refused("X-Token", &line), ("value", credential.len()));
    assert_eq!(refused("X-Token", "a\nb"), ("value", 1));
    assert_eq!(refused("X-Token", "\rb"), ("value", 0));
    assert_eq!(refused("X-Token", "\u{e9}\0"), ("value", 0));
    assert_eq!(refused("X-Token", "a\0\u{e9}"), ("value", 1));
    assert_eq!(refused("", "a"), ("name", 0));
    assert_eq!(refused("X Token", "a"), ("name", 1));
    assert_eq!(refused("X-Token:", "a"), ("name", 7));
    assert_eq!(refused("X-T\u{f6}ken", "a"), ("name", 3));
    assert_eq!(
        refused(&format!("X-{credential}\n"), "a\n"),
        ("name", credential.len() + 2)
    );
}

#[test]
fn a_value_is_a_field_value_of_rfc_9110_in_ascii_and_a_name_any_token() {
    let refused = |value: &str| {
        let fault = Headers::unwritable("X", value).unwrap();
        (fault.reason(), fault.at())
    };
    assert_eq!(refused(" a"), (HeaderKind::Value, 0));
    assert_eq!(refused("a "), (HeaderKind::Value, 1));
    assert_eq!(refused("\t"), (HeaderKind::Value, 0));
    assert_eq!(refused(" "), (HeaderKind::Value, 0));
    assert_eq!(refused("a\t"), (HeaderKind::Value, 1));
    assert_eq!(refused("a\u{1}b"), (HeaderKind::Value, 1));
    assert_eq!(refused("del\u{7f}"), (HeaderKind::Value, 3));
    assert_eq!(refused("e\u{1f} "), (HeaderKind::Value, 1));
    assert_eq!(refused("caf\u{e9}"), (HeaderKind::Value, 3));
    assert_eq!(refused("\u{e9}"), (HeaderKind::Value, 0));
    assert_eq!(refused("bot/\u{20ac}\n"), (HeaderKind::Value, 4));
    let mut headers = Headers::new();
    let kept = [
        ("!#$%&'*+-.^_`|~0aZ", "tab\tand space cafe~"),
        ("X-Empty", ""),
        ("X-One", "!"),
    ];
    for (name, value) in kept {
        headers.add(name, SecretText::plain(value));
    }
    assert_eq!(headers.unsendable(), None);
    let held: Vec<(String, String)> = headers
        .iter()
        .map(|(name, value)| (name.clone(), value.expose().to_string()))
        .collect();
    assert_eq!(
        held,
        kept.map(|(name, value)| (name.to_owned(), value.to_owned()))
    );
}

#[test]
fn a_header_received_is_malformed_only_where_rfc_9110_refuses_it() {
    let malformed = |name: &str, value: &str| {
        Headers::malformed(name, value).map(|fault| (fault.reason(), fault.at()))
    };
    for value in ["caf\u{e9}", "\u{e9}", "a\tb \u{20ac}", "", "\u{80}"] {
        assert_eq!(malformed("X-Note", value), None, "{value:?}");
        assert!(Headers::unwritable("X-Note", value).is_some() || value.is_empty());
    }
    assert_eq!(
        malformed("X-Note", "caf\u{e9} "),
        Some((HeaderKind::Value, 5))
    );
    assert_eq!(malformed("X-Note", " \u{e9}"), Some((HeaderKind::Value, 0)));
    assert_eq!(
        malformed("X-Note", "\u{e9}\r\n"),
        Some((HeaderKind::Value, 2))
    );
    assert_eq!(malformed("X-Note", "a\u{7f}"), Some((HeaderKind::Value, 1)));
    assert_eq!(malformed("X-N\u{f6}te", "a"), Some((HeaderKind::Name, 3)));
    assert_eq!(malformed("", "a"), Some((HeaderKind::Name, 0)));
}

#[test]
fn a_header_set_in_place_of_a_refused_one_leaves_the_refusal() {
    let mut headers = Headers::new();
    headers.add("User-Agent", SecretText::plain("bot\n"));
    headers.add("user-agent", SecretText::plain("\0"));
    headers.set("USER-AGENT", SecretText::plain("bot"));
    assert_eq!(headers.to_string(), "USER-AGENT: bot");
    let why = headers.unsendable().unwrap();
    assert_eq!((why.reason(), why.at()), (HeaderKind::Value, 3));
}

#[test]
fn the_first_header_refused_is_the_reason_whatever_follows() {
    let mut headers = Headers::new();
    headers.add("X-A", SecretText::plain("a\n"));
    headers.add("X B", SecretText::plain("b"));
    headers.add("X-C", SecretText::plain("c"));
    assert_eq!(headers.to_string(), "X-C: c");
    let why = headers.unsendable().unwrap();
    assert_eq!((why.reason(), why.at()), (HeaderKind::Value, 1));
    // Set in place of a header held, the refused one leaves nothing of it.
    headers.set("x-c", SecretText::plain("\0"));
    assert_eq!(headers.iter().count(), 0);
    assert_eq!(headers.unsendable().map(|why| why.kind()), Some("value"));
    assert_ne!(headers, Headers::new());
}

#[test]
fn headers_received_are_held_as_they_arrived_and_cannot_be_sent_as_they_are() {
    let folded = Headers::received([("X-Folded", "a\r\n b"), ("X Spaced", "c"), ("Accept", "d")]);
    assert_eq!(read(&folded, "x-folded").as_deref(), Some("a\r\n b"));
    assert_eq!(read(&folded, "x spaced").as_deref(), Some("c"));
    let why = folded.unsendable().unwrap();
    assert_eq!((why.kind(), why.at()), ("value", 1));
    let spaced = Headers::received([("Accept", "d"), ("X Spaced", "c")]);
    assert_eq!(
        spaced.unsendable().map(|why| (why.kind(), why.at())),
        Some(("name", 1))
    );
    assert_eq!(Headers::received([("Accept", "d")]).unsendable(), None);
}

#[test]
fn a_header_s_fault_is_worded_by_its_rule_and_its_byte() {
    let mut headers = Headers::new();
    headers.add("X:", SecretText::plain("a"));
    assert_eq!(
        headers.unsendable().unwrap().to_string(),
        "a header's name is a token of RFC 9110, at byte 1"
    );
    let mut headers = Headers::new();
    headers.add("X", SecretText::plain("a\r"));
    assert_eq!(
        headers.unsendable().unwrap().to_string(),
        "a header's value is ASCII, with no control byte but a tab and no white space at either \
         end, at byte 1"
    );
    assert_eq!(HeaderKind::Name.name(), "name");
    assert_eq!(HeaderKind::Value.name(), "value");
}

/// A value of `before` and then the secret `value` named `name`, where it has
/// one.
fn bearing(before: &str, name: Option<&str>, value: &str) -> SecretText {
    SecretText::plain(before).and_secret(Secret::named_if(name, value))
}

#[test]
fn a_fault_in_a_named_secret_names_the_secret_and_never_its_value() {
    let token = ["tok", "\u{1}", "en"].concat();
    let mut headers = Headers::new();
    headers.add(
        "Authorization",
        bearing("Bearer ", Some("FORGE_TOKEN"), &token),
    );
    let why = headers.unsendable().unwrap();
    assert_eq!((why.kind(), why.at()), ("value", 10));
    assert_eq!(why.secret(), Some("FORGE_TOKEN"));
    assert_eq!(
        why.to_string(),
        "a header's value is ASCII, with no control byte but a tab and no white space at either \
         end, at byte 10, in the secret FORGE_TOKEN"
    );
    assert!(!format!("{why:?}").contains("tok"), "{why:?}");
    // The last byte of a secret, and its first where nothing comes before
    // it, are its own.
    for (before, value, at) in [
        ("Bearer ", "token\n", 12),
        ("", " key", 0),
        ("", "caf\u{e9}", 3),
    ] {
        let mut headers = Headers::new();
        headers.add("X-Key", bearing(before, Some("API_KEY"), value));
        let why = headers.unsendable().unwrap();
        assert_eq!((why.at(), why.secret()), (at, Some("API_KEY")), "{value:?}");
    }
}

#[test]
fn a_fault_outside_a_named_secret_names_none() {
    let refused = |value: SecretText| {
        let mut headers = Headers::new();
        headers.add("Authorization", value);
        headers
            .unsendable()
            .map(|why| (why.at(), why.secret().map(str::to_owned)))
    };
    // A scheme followed by an empty secret ends in its own space.
    assert_eq!(
        refused(bearing("Bearer ", Some("TOKEN"), "")),
        Some((6, None))
    );
    assert_eq!(
        refused(bearing("Be\0arer ", Some("TOKEN"), "abc")),
        Some((2, None))
    );
    assert_eq!(
        refused(bearing("Bearer ", Some("TOKEN"), "abc").and("\n")),
        Some((10, None))
    );
    // A secret with no name is named by nothing, and so is a fault in a
    // header's name.
    assert_eq!(
        refused(bearing("Bearer ", None, "a\u{1}b")),
        Some((8, None))
    );
    let mut headers = Headers::new();
    headers.add("X Key", bearing("", Some("TOKEN"), "\n"));
    let why = headers.unsendable().unwrap();
    assert_eq!((why.kind(), why.secret()), ("name", None));
    assert_eq!(refused(bearing("Bearer ", Some("TOKEN"), "abc")), None);
    assert_eq!(Headers::unwritable("X", "a\n").unwrap().secret(), None);
}

#[test]
fn the_first_refused_header_names_its_own_secret_whatever_is_set_after_it() {
    let mut headers = Headers::new();
    headers.add("X-A", bearing("", Some("FIRST"), "a\n"));
    headers.add("X-B", bearing("", Some("SECOND"), "b\n"));
    headers.set("X-A", SecretText::plain("a"));
    assert_eq!(headers.unsendable().unwrap().secret(), Some("FIRST"));
    // A header held that cannot be written, as one received may be, names
    // no secret: a received value's secret has no name.
    let received = Headers::received([("X-Token", "a\u{1}")]);
    let why = received.unsendable().unwrap();
    assert_eq!((why.at(), why.secret()), (1, None));
}

#[test]
fn a_value_received_as_bytes_is_read_a_character_for_each_byte() {
    let headers = Headers::received_bytes([
        ("X-Note", &b"caf\xe9"[..]),
        ("X-Said", "caf\u{e9}".as_bytes()),
        ("Content-Type", &b"text/plain"[..]),
        ("X-High", &[0x80, 0xff, b'a'][..]),
    ]);
    assert_eq!(read(&headers, "x-note").as_deref(), Some("caf\u{e9}"));
    // UTF-8 is not taken for itself: each of its bytes is a character.
    assert_eq!(read(&headers, "x-said").as_deref(), Some("caf\u{c3}\u{a9}"));
    assert_eq!(read(&headers, "x-high").as_deref(), Some("\u{80}\u{ff}a"));
    // Held as received headers are: a secret unless known to carry none.
    assert_eq!(
        headers.to_string().lines().nth(2),
        Some("Content-Type: text/plain")
    );
    assert!(!headers.to_string().contains("caf"));
    // Each character's number is the byte it was read from.
    let back = isomorphic_bytes(&read(&headers, "x-high").unwrap());
    assert_eq!(back, Ok(vec![0x80, 0xff, b'a']));
    assert_eq!(isomorphic(b""), "");
    assert_eq!(isomorphic_bytes(""), Ok(Vec::new()));
    assert_eq!(isomorphic_bytes("a\u{100}"), Err(1));
}
