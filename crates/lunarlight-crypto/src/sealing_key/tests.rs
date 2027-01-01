use super::*;

/// What a key seals and opens is held by the vectors of `seal-under/` and
/// `open-under/`, with a sealer that seals.
#[test]
fn a_key_is_of_32_bytes_and_shows_its_name_alone() {
    let key = SealingKey::new(Secret::named("INVITE_KEY", b"k".repeat(32))).unwrap();
    assert_eq!(key.name(), Some("INVITE_KEY"));
    assert_eq!(key.secret().expose().len(), SEALING_KEY_LENGTH);
    assert_eq!(key.to_string(), "[REDACTED:INVITE_KEY]");
    let shown = format!("{key:?}");
    assert!(shown.starts_with("SealingKey("), "{shown}");
    assert!(shown.contains("INVITE_KEY"), "{shown}");
    assert!(!shown.contains("kk"), "{shown}");
    for length in [0, 31, 33, 64] {
        let refused = SealingKey::new(Secret::named("INVITE_KEY", vec![1; length])).unwrap_err();
        assert_eq!(refused.reason(), Reason::Invalid, "{length}");
        assert_eq!(refused.name(), Some("INVITE_KEY"), "{length}");
    }
}

/// What is sealed today opens by these for as long as it is kept.
#[test]
fn the_form_is_fixed() {
    assert_eq!((SEALING_KEY_LENGTH, SEALING_KEY_VERSION), (32, 1));
    assert_eq!(SEALING_KEY_PURPOSE, "lunarlight/sealing-key/1");
}
