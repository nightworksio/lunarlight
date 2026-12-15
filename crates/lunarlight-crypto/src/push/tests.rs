use super::*;

/// The authentication secret of RFC 8291, section 5.
const AUTH: &str = "BTBZMqHH6r4Tts7J_aSIgg";

/// The browser's public key of the same section.
const RECEIVER: &str =
    "BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4";

#[test]
fn a_subscription_is_read_from_what_the_push_api_hands_out() {
    let read =
        Subscription::from_base64url(RECEIVER, &Secret::named("AUTH", AUTH.to_owned())).unwrap();
    assert_eq!(read.public().to_base64url(), RECEIVER);
    assert_eq!(read.auth().name(), Some("AUTH"));
    assert_eq!(read.auth().secret().expose()[..2], [0x05, 0x30]);
    let shown = format!("{read:?} {}", read.auth());
    assert!(shown.contains(RECEIVER), "{shown}");
    assert!(shown.contains("AUTH"), "{shown}");
    assert!(!shown.contains(AUTH) && !shown.contains("48"), "{shown}");
    let made = Subscription::new(*read.public(), read.auth().clone());
    assert_eq!(made.public(), read.public());
}

#[test]
fn an_auth_secret_is_16_bytes() {
    let auth = AuthSecret::new(&Secret::new(vec![1; AUTH_LENGTH])).unwrap();
    assert_eq!(auth.name(), None);
    assert_eq!(auth.secret().expose(), &[1; 16]);
    assert!(format!("{auth:?}").starts_with("AuthSecret("));
    assert_eq!(auth.to_string(), auth.secret().to_string());
    for length in [0, 15, 17] {
        let refused = AuthSecret::new(&Secret::named("AUTH", vec![1; length])).unwrap_err();
        assert_eq!(
            (refused.reason(), refused.name()),
            (Reason::Invalid, Some("AUTH"))
        );
    }
    let unread = AuthSecret::from_base64url(&Secret::named("AUTH", "BTBZ+qHH".to_owned()));
    assert_eq!(unread.as_ref().unwrap_err().reason(), Reason::Encoding);
    assert_eq!(unread.unwrap_err().name(), Some("AUTH"));
    let short = AuthSecret::from_base64url(&Secret::named("AUTH", "BTBZ".to_owned()));
    assert_eq!(short.as_ref().unwrap_err().reason(), Reason::Invalid);
    assert_eq!(short.unwrap_err().name(), Some("AUTH"));
    let unnamed = AuthSecret::from_base64url(&Secret::new(AUTH.to_owned())).unwrap();
    assert_eq!(unnamed.name(), None);
}

#[test]
fn a_subscription_with_a_key_or_a_secret_that_cannot_be_read_is_refused() {
    let auth = Secret::named("AUTH", AUTH.to_owned());
    let bad_key = Subscription::from_base64url("BCVx", &auth).unwrap_err();
    assert_eq!((bad_key.reason(), bad_key.name()), (Reason::Invalid, None));
    let bad_auth =
        Subscription::from_base64url(RECEIVER, &Secret::named("AUTH", "x".to_owned())).unwrap_err();
    assert_eq!(bad_auth.name(), Some("AUTH"));
}

#[test]
fn a_coding_is_its_record_size_and_key_id() {
    let coding = Coding::new(25, b"a1");
    assert_eq!((coding.record_size, coding.key_id), (25, b"a1".as_slice()));
    assert_eq!(
        (
            SALT_LENGTH,
            FEWEST_RECORD_BYTES,
            PUSH_RECORD_SIZE,
            MOST_PUSH_BYTES
        ),
        (16, 18, 4096, 3993)
    );
}

#[test]
fn a_coded_body_is_read_from_its_header_and_one_cut_short_is_not() {
    let mut sealed = vec![7; SALT_LENGTH];
    sealed.extend_from_slice(&FEWEST_RECORD_BYTES.to_be_bytes());
    sealed.extend_from_slice(&[2, b'a', b'1', 9, 9]);
    let read = Coded::read(&sealed).unwrap();
    let records: &[u8] = &[9, 9];
    assert_eq!(
        read,
        Coded {
            salt: [7; SALT_LENGTH],
            coding: Coding::new(FEWEST_RECORD_BYTES, b"a1"),
            records,
        }
    );
    let header = SALT_LENGTH + 4 + 1 + 2;
    assert_eq!(Coded::read(&sealed[..header]).unwrap().records, b"");
    for cut in 0..header {
        assert_eq!(Coded::read(&sealed[..cut]), None, "cut at {cut}");
    }
    sealed[SALT_LENGTH + 3] = 17;
    assert_eq!(Coded::read(&sealed), None);
}
