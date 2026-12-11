use super::*;

use lunarlight_secret::SecretText;

use crate::{Method, Request};

#[test]
fn a_key_is_printable_ascii_and_spaces_within() {
    for key in [
        "a",
        "8e03978e-40d5-43e8-bc93-6894a57f9324",
        "order 17 try 2",
        "!~",
        "a\"b\"",
    ] {
        assert_eq!(IdempotencyKey::new(key).unwrap().as_str(), key);
    }
    let most = "k".repeat(MOST_BYTES);
    assert_eq!(IdempotencyKey::new(&most).unwrap().to_string(), most);
}

#[test]
fn a_key_that_could_end_its_header_or_read_two_ways_is_refused_where_it_goes_wrong() {
    for (key, kind, at) in [
        ("", IdempotencyKeyKind::Empty, 0),
        (" a", IdempotencyKeyKind::Character, 0),
        ("a ", IdempotencyKeyKind::Character, 1),
        (" ", IdempotencyKeyKind::Character, 0),
        ("a\r\nX-Other: 1", IdempotencyKeyKind::Character, 1),
        ("a\tb", IdempotencyKeyKind::Character, 1),
        ("caf\u{e9}", IdempotencyKeyKind::Character, 3),
        ("a\u{7f}", IdempotencyKeyKind::Character, 1),
        ("\"abc\"", IdempotencyKeyKind::Character, 0),
        ("\"abc", IdempotencyKeyKind::Character, 0),
    ] {
        let refused = IdempotencyKey::new(key).unwrap_err();
        assert_eq!((refused.reason(), refused.at()), (kind, at), "{key:?}");
        assert_eq!(refused.kind(), kind.name());
    }
    let long = "k".repeat(MOST_BYTES + 1);
    let refused = IdempotencyKey::new(&long).unwrap_err();
    assert_eq!((refused.kind(), refused.at()), ("too_long", MOST_BYTES));
}

#[test]
fn a_random_key_is_a_version_4_uuid() {
    let key = IdempotencyKey::from_random([0xFF; 16]);
    assert_eq!(key.as_str(), "ffffffff-ffff-4fff-bfff-ffffffffffff");
    let key = IdempotencyKey::from_random([0; 16]);
    assert_eq!(key.as_str(), "00000000-0000-4000-8000-000000000000");
    let key = IdempotencyKey::from_random(
        *b"\x01\x23\x45\x67\x89\xab\xcd\xef\x01\x23\x45\x67\x89\xab\xcd\xef",
    );
    assert_eq!(key.as_str(), "01234567-89ab-4def-8123-456789abcdef");
}

#[test]
fn a_service_reads_the_one_key_bare_or_quoted() {
    let read = |pairs: &[(&str, &str)]| {
        IdempotencyKey::read(&Headers::received(pairs.iter().copied()))
            .map(|key| key.as_str().to_owned())
    };
    assert_eq!(
        read(&[("idempotency-key", " abc ")]).as_deref(),
        Some("abc")
    );
    assert_eq!(
        read(&[("Idempotency-Key", r#""a \"b\" \\c""#)]).as_deref(),
        Some(r#"a "b" \c"#)
    );
    for refused in [
        &[][..],
        &[("Idempotency-Key", "a"), ("idempotency-key", "a")][..],
        &[("Idempotency-Key", "")][..],
        &[("Idempotency-Key", "\"abc")][..],
        &[("Idempotency-Key", "\"a\"b")][..],
        &[("Idempotency-Key", "\"a\\b\"")][..],
        &[("Idempotency-Key", "\"a\\")][..],
        &[("Idempotency-Key", "\"\"")][..],
        &[("Idempotency-Key", "\" a\"")][..],
    ] {
        assert_eq!(read(refused), None, "{refused:?}");
    }
}

#[test]
fn a_request_carries_its_key_once_and_may_be_sent_again() {
    let key = IdempotencyKey::new("try-1").unwrap();
    let request = Request::new(
        Method::Post,
        SecretText::plain("https://api.example/charges"),
    )
    .header("idempotency-key", SecretText::plain("old"))
    .idempotent(&key);
    let carried: Vec<String> = request
        .headers
        .all(HEADER)
        .map(|value| value.expose().to_string())
        .collect();
    assert_eq!(carried, ["try-1"]);
    assert!(request.repeats());
    assert!(format!("{request}").contains("Idempotency-Key: try-1"));
}

#[test]
fn an_error_says_where_and_what_rule() {
    let refused = IdempotencyKey::new("a b ").unwrap_err();
    assert_eq!(
        refused.to_string(),
        "an idempotency key is printable ASCII and spaces, with no space at an end and no `\"` first, at byte 3"
    );
    assert_eq!(
        IdempotencyKey::new("").unwrap_err().to_string(),
        "an idempotency key is not empty, at byte 0"
    );
    assert_eq!(
        IdempotencyKeyKind::TooLong.to_string(),
        "an idempotency key is at most 255 bytes"
    );
}

#[test]
fn a_uuid_is_five_hyphenated_groups_of_hexadecimal_digits() {
    for text in [
        "8e03978e-40d5-43e8-bc93-6894a57f9324",
        "8E03978E-40D5-43E8-BC93-6894A57F9324",
        "00000000-0000-0000-0000-000000000000",
    ] {
        assert!(is_uuid(text), "{text}");
    }
    for text in [
        "",
        "8e03978e40d543e8bc936894a57f9324",
        "8e03978e-40d5-43e8-bc93",
        "8e03978e-40d5-43e8-bc93-6894a57f9324-0",
        "8e03978e-40d5-43e8-bc93-6894a57f932",
        "8e03978e-40d5-43e8-bc93-6894a57f93245",
        "8e03978e-40d5-43e8-bc93-6894a57f932g",
        "8e03978-e40d5-43e8-bc93-6894a57f9324",
        "8e03978e-40d5-43e8-bc93-6894a57f932\u{e9}",
    ] {
        assert!(!is_uuid(text), "{text}");
    }
}

#[test]
fn a_uuid_is_written_in_lower_case_and_read_in_either() {
    let bytes = [
        0x8e, 0x03, 0x97, 0x8e, 0x40, 0xd5, 0x43, 0xe8, 0xbc, 0x93, 0x68, 0x94, 0xa5, 0x7f, 0x93,
        0x24,
    ];
    assert_eq!(uuid_text(&bytes), "8e03978e-40d5-43e8-bc93-6894a57f9324");
    assert_eq!(uuid_text(&[0; 16]), "00000000-0000-0000-0000-000000000000");
    assert_eq!(
        uuid_text(&[0xff; 16]),
        "ffffffff-ffff-ffff-ffff-ffffffffffff"
    );
    assert_eq!(
        uuid_bytes("8e03978e-40d5-43e8-bc93-6894a57f9324"),
        Some(bytes)
    );
    assert_eq!(
        uuid_bytes("8E03978E-40D5-43E8-BC93-6894A57F9324"),
        Some(bytes)
    );
    assert_eq!(uuid_bytes(&uuid_text(&[0xff; 16])), Some([0xff; 16]));
    for text in [
        "",
        "8e03978e40d543e8bc936894a57f9324",
        "8e03978e-40d5-43e8-bc93-6894a57f932g",
        "8e03978-e40d5-43e8-bc93-6894a57f9324",
    ] {
        assert_eq!(uuid_bytes(text), None, "{text}");
    }
}
