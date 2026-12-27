use super::*;

fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

#[test]
fn json_is_read_within_its_bytes_with_each_key_once() {
    let read = |text: &str, most| json::<Vec<u8>>(text.as_bytes(), most);
    assert_eq!(read("[1,2]", 5), Some(vec![1, 2]));
    assert_eq!(read("[1,2]", 4), None);
    assert_eq!(json::<Vec<u8>>(b"[\xff]", 9), None);
    let twice = json::<WrittenPeriod>(br#"{"start":"a","start":"b"}"#, 99);
    assert!(twice.is_none());
}

#[test]
fn bytes_are_base64_of_either_alphabet_with_its_padding() {
    assert_eq!(bytes("-_8="), Some(vec![0xfb, 0xff]));
    assert_eq!(bytes("+/8="), Some(vec![0xfb, 0xff]));
    assert_eq!(bytes("+/8"), None);
    assert_eq!(bytes("+_8="), None);
}

#[test]
fn an_integer_is_a_number_or_a_text_and_none_is_below_zero() {
    let read = |text: &str| Int::of(Some(&serde_json::from_str(text).unwrap()));
    assert_eq!(Int::of(None), Some(0));
    assert_eq!(read("7"), Some(7));
    assert_eq!(read(r#""7""#), Some(7));
    assert_eq!(
        read(r#""9223372036854775807""#),
        Some(i64::MAX.unsigned_abs())
    );
    assert_eq!(read(r#""9223372036854775808""#), None);
    assert_eq!(read("-1"), None);
    assert_eq!(read(r#""-1""#), None);
    assert_eq!(read(r#""seven""#), None);
}

#[test]
fn a_hash_has_a_name_in_protocol_buffers_and_one_in_a_digest_set() {
    for (hash, proto, name) in [
        (Hash::Sha256, "SHA2_256", "sha256"),
        (Hash::Sha384, "SHA2_384", "sha384"),
        (Hash::Sha512, "SHA2_512", "sha512"),
    ] {
        assert_eq!(hash_of(proto), Some(hash));
        assert_eq!(hash_named(name), Some(hash));
        assert_eq!(hash_of(name), None);
        assert_eq!(hash_named(proto), None);
    }
}

#[test]
fn a_period_holds_from_its_start_through_its_end() {
    let period = |start: Option<&str>, end: Option<&str>| {
        Period::of(&WrittenPeriod {
            start: start.map(str::to_owned),
            end: end.map(str::to_owned),
        })
    };
    let both = period(Some("2026-01-01T00:00:00Z"), Some("2026-01-02T00:00:00Z")).unwrap();
    assert!(!both.holds(at("2025-12-31T23:59:59Z")));
    assert!(both.holds(at("2026-01-01T00:00:00Z")));
    assert!(both.holds(at("2026-01-02T00:00:00Z")));
    assert!(!both.holds(at("2026-01-02T00:00:01Z")));
    let open = period(Some("2026-01-01T00:00:00Z"), None).unwrap();
    assert!(open.holds(at("2999-01-01T00:00:00Z")));

    assert_eq!(period(None, Some("2026-01-02T00:00:00Z")), None);
    assert_eq!(period(Some("then"), None), None);
    assert_eq!(period(Some("2026-01-01T00:00:00Z"), Some("then")), None);
}
