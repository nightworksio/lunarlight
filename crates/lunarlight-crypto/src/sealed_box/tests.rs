use super::*;

#[test]
fn a_public_key_is_its_32_bytes_and_nothing_else() {
    let key = BoxPublicKey::new(&[7; 32]).unwrap();
    assert_eq!(key.as_bytes(), &[7; 32]);
    assert_eq!(key, BoxPublicKey::from([7; 32]));
    for length in [0, 31, 33] {
        let refused = BoxPublicKey::new(&vec![7; length]).unwrap_err();
        assert_eq!(refused.reason(), Reason::Invalid);
        assert_eq!(refused.name(), None);
    }
    assert_eq!((BOX_KEY_LENGTH, BOX_SEAL_BYTES), (32, 48));
}

#[test]
fn a_private_key_is_32_bytes_and_shows_its_name_alone() {
    let key = BoxPrivateKey::new(&Secret::named("BOX", vec![0xab; 32])).unwrap();
    assert_eq!(key.name(), Some("BOX"));
    assert_eq!(key.secret().expose(), &[0xab; 32]);
    let shown = format!("{key:?} {key}");
    assert!(shown.starts_with("BoxPrivateKey("), "{shown}");
    assert!(shown.contains("BOX"), "{shown}");
    assert!(
        !shown.contains("171") && !shown.contains("ab, ab"),
        "{shown}"
    );
    assert_eq!(key.to_string(), key.secret().to_string());
    assert_eq!(
        BoxPrivateKey::new(&Secret::new(vec![0; 32]))
            .unwrap()
            .name(),
        None
    );
    for length in [0, 31, 33] {
        let refused = BoxPrivateKey::new(&Secret::named("BOX", vec![1; length])).unwrap_err();
        assert_eq!(refused.reason(), Reason::Invalid);
        assert_eq!(refused.name(), Some("BOX"));
    }
}
