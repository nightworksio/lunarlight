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

#[test]
fn a_coding_is_written_where_its_record_size_and_key_id_fit_a_header() {
    assert!(Coding::new(FEWEST_RECORD_BYTES, &[1; 255]).writable());
    assert!(!Coding::new(FEWEST_RECORD_BYTES - 1, b"").writable());
    assert!(!Coding::new(FEWEST_RECORD_BYTES, &[1; 256]).writable());
    let salt = [7; SALT_LENGTH];
    assert!(Coding::new(17, b"").framed(&salt, b"", 0).is_none());
    assert!(Coding::new(18, &[1; 256]).framed(&salt, b"", 0).is_none());
}

#[test]
fn a_body_is_framed_in_full_records_with_their_delimiters_and_the_last_padded() {
    let salt = [7; SALT_LENGTH];
    // Records of 20 bytes hold 4 with the tag: 3 of the body and the
    // delimiter.
    let framed = Coding::new(20, b"k").framed(&salt, b"abcdefg", 1).unwrap();
    let mut header = salt.to_vec();
    header.extend_from_slice(&[0, 0, 0, 20, 1, b'k']);
    assert_eq!(framed.header(), header);
    assert_eq!(format!("{framed:?}"), "Framed { header: 22, records: 3 }");
    let (written, records) = framed.into_parts();
    assert_eq!(written, header);
    let records: Vec<&[u8]> = records.iter().map(|record| record.as_slice()).collect();
    assert_eq!(records, [&b"abc\x01"[..], b"def\x01", b"g\x02\x00"]);
    // A body of nothing is one record of its delimiter.
    let (_, empty) = Coding::new(20, b"")
        .framed(&salt, b"", 0)
        .unwrap()
        .into_parts();
    assert_eq!(empty.len(), 1);
    assert_eq!(empty[0].as_slice(), [2]);
}

#[test]
fn the_last_record_holds_padding_up_to_its_room_and_no_more() {
    let salt = [7; SALT_LENGTH];
    let coding = Coding::new(20, b"");
    let (_, records) = coding.framed(&salt, b"ab", 1).unwrap().into_parts();
    assert_eq!(records[0].as_slice(), b"ab\x02\x00");
    assert!(coding.framed(&salt, b"ab", 2).is_none());
    assert!(coding.framed(&salt, b"ab", usize::MAX).is_none());
}

#[test]
fn each_record_is_made_at_its_length_and_never_grown() {
    // A buffer that grows is moved, and what it held is let go of unzeroed:
    // a record whose room is its length was never moved.
    let salt = [7; SALT_LENGTH];
    for (plain, padding) in [(&b"abcdefg"[..], 1), (b"abcdef", 0), (b"", 3)] {
        let (_, records) = Coding::new(20, b"")
            .framed(&salt, plain, padding)
            .unwrap()
            .into_parts();
        for record in &records {
            assert_eq!(record.capacity(), record.len());
        }
    }
}

#[test]
fn the_nonce_of_a_record_counts_in_its_last_bytes() {
    let first = [0xff; RECORD_NONCE_LENGTH];
    assert_eq!(record_nonce(&first, 0), first);
    let mut second = first;
    second[11] = 0xfe;
    assert_eq!(record_nonce(&first, 1), second);
    let mut far = first;
    far[8] = 0xfe;
    far[11] = 0xfe;
    assert_eq!(record_nonce(&first, (1 << 24) + 1), far);
    assert_eq!(record_nonce(&first, usize::MAX)[..4], first[..4]);
    assert_eq!(RECORD_TAG_LENGTH, 16);
}

#[test]
fn a_record_holds_what_is_before_the_delimiter_its_place_asks_for() {
    assert_eq!(record_text(b"ab\x02\x00\x00", true), Some(&b"ab"[..]));
    assert_eq!(record_text(b"ab\x01", false), Some(&b"ab"[..]));
    assert_eq!(record_text(b"\x02", true), Some(&b""[..]));
    assert_eq!(record_text(b"ab\x01", true), None);
    assert_eq!(record_text(b"ab\x02", false), None);
    assert_eq!(record_text(b"\x00\x00", true), None);
    assert_eq!(record_text(b"", true), None);
}

#[test]
fn a_coded_body_s_records_are_cut_at_its_record_size() {
    let mut sealed = vec![7; SALT_LENGTH];
    sealed.extend_from_slice(&FEWEST_RECORD_BYTES.to_be_bytes());
    sealed.push(0);
    assert_eq!(Coded::read(&sealed).unwrap().sealed_records(), None);
    sealed.extend_from_slice(&[1; 18]);
    sealed.extend_from_slice(&[2; 5]);
    let records = Coded::read(&sealed).unwrap().sealed_records().unwrap();
    assert_eq!(records, [&[1; 18][..], &[2; 5][..]]);
}
