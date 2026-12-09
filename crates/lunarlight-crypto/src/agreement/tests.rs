use super::*;

/// The browser's public key of RFC 8291, section 5.
const RECEIVER: &str =
    "BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4";

/// The browser's private key of the same section.
const RECEIVER_PRIVATE: &str = "q1dXpw3UpT5VOmu_cf_v6ih07Aems3njxI-JWgLcM94";

#[test]
fn a_public_key_is_an_uncompressed_point_and_shows_it() {
    let key = AgreementPublicKey::from_base64url(RECEIVER).unwrap();
    assert_eq!(key.as_bytes().len(), AGREEMENT_PUBLIC_LENGTH);
    assert_eq!(key.as_bytes()[0], 4);
    assert_eq!(key.to_base64url(), RECEIVER);
    assert_eq!(AgreementPublicKey::new(key.as_bytes()), Ok(key));
    assert_eq!(
        format!("{key:?}"),
        format!("AgreementPublicKey({RECEIVER:?})")
    );
    let spaced = AgreementPublicKey::from_base64url(&format!(" {RECEIVER}\n")).unwrap_err();
    assert_eq!(spaced.reason(), Reason::Encoding);
}

#[test]
fn a_public_key_of_another_length_or_form_is_refused() {
    for length in [0, 33, 64, 66] {
        let refused = AgreementPublicKey::new(&vec![4; length]).unwrap_err();
        assert_eq!(refused.reason(), Reason::Invalid, "{length}");
    }
    let compressed = AgreementPublicKey::new(&[2; 65]).unwrap_err();
    assert_eq!(compressed.reason(), Reason::Unsupported);
    let padded = AgreementPublicKey::from_base64url(&format!("{RECEIVER}=")).unwrap_err();
    assert_eq!(padded.reason(), Reason::Encoding);
    let standard = AgreementPublicKey::from_base64url("BCVx+r7N").unwrap_err();
    assert_eq!(standard.reason(), Reason::Encoding);
    assert_eq!((AGREEMENT_PRIVATE_LENGTH, AGREED_LENGTH), (32, 32));
}

#[test]
fn a_private_key_is_32_bytes_and_shows_its_name_alone() {
    let key = AgreementPrivateKey::from_base64url(&Secret::named(
        "PUSH_KEY",
        RECEIVER_PRIVATE.to_owned(),
    ))
    .unwrap();
    assert_eq!(key.name(), Some("PUSH_KEY"));
    assert_eq!(key.secret().expose()[0], 0xab);
    let shown = format!("{key:?} {key}");
    assert!(shown.starts_with("AgreementPrivateKey("), "{shown}");
    assert!(shown.contains("PUSH_KEY"), "{shown}");
    assert!(!shown.contains("171") && !shown.contains("q1dX"), "{shown}");
    assert_eq!(key.to_string(), key.secret().to_string());
    let bytes = AgreementPrivateKey::new(&Secret::new(key.secret().expose().to_vec())).unwrap();
    assert_eq!(bytes.secret().expose(), key.secret().expose());
    assert_eq!(bytes.name(), None);
    let unnamed = AgreementPrivateKey::from_base64url(&Secret::new(RECEIVER_PRIVATE.to_owned()));
    assert_eq!(unnamed.unwrap().name(), None);
}

#[test]
fn a_private_key_of_another_length_or_encoding_is_refused_by_its_name() {
    for length in [0, 31, 33] {
        let refused = AgreementPrivateKey::new(&Secret::named("K", vec![1; length])).unwrap_err();
        assert_eq!(refused.reason(), Reason::Invalid);
        assert_eq!(refused.name(), Some("K"));
    }
    let short = AgreementPrivateKey::from_base64url(&Secret::named("K", "q1dX".to_owned()));
    assert_eq!(short.as_ref().unwrap_err().reason(), Reason::Invalid);
    assert_eq!(short.unwrap_err().name(), Some("K"));
    let unreadable = AgreementPrivateKey::from_base64url(&Secret::named("K", "q1d+".to_owned()));
    assert_eq!(unreadable.as_ref().unwrap_err().reason(), Reason::Encoding);
    assert_eq!(unreadable.unwrap_err().name(), Some("K"));
}
