use super::*;

/// The base64url of the bytes 0 to 15.
const NONCE: &str = "AAECAwQFBgcICQoLDA0ODw";

/// The parts of a token of this form, its signature 32 zero bytes.
fn good() -> [String; 8] {
    [
        "llt1",
        "k1",
        "invite",
        "1800000000",
        "1800086400",
        NONCE,
        "",
        &"A".repeat(43),
    ]
    .map(str::to_owned)
}

/// A token of [`good`]'s parts, with the one at `at` written `part`.
fn with(at: usize, part: &str) -> String {
    let mut parts = good();
    parts[at] = part.to_owned();
    parts.join(".")
}

fn kind(token: &str) -> Kind {
    read(token).unwrap_err()
}

#[test]
fn a_token_is_read_as_its_parts_and_the_text_its_signature_is_over() {
    let token = good().join(".");
    let parts = read(&token).unwrap();
    assert_eq!(
        parts,
        Parts {
            key_id: "k1",
            purpose: "invite",
            issued: 1_800_000_000,
            expires: 1_800_086_400,
            subject: None,
            signed: &token[..token.len() - 44],
            signature: vec![0; 32],
        }
    );
    let nonce: Vec<u8> = (0..16).collect();
    assert_eq!(
        unsigned("k1", "invite", 1_800_000_000, 1_800_086_400, &nonce, None),
        parts.signed
    );
    assert_eq!(
        signed(parts.signed),
        [b"lunarlight-token\n".as_slice(), parts.signed.as_bytes()].concat()
    );
}

#[test]
fn a_subject_is_its_utf8_in_base64url() {
    let token = with(6, "cHJvamVjdC3wn5CZ");
    assert_eq!(read(&token).unwrap().subject.as_deref(), Some("project-🐙"));
    let nonce = [0; 16];
    assert!(unsigned("k", "p", 0, 1, &nonce, Some("project-🐙")).ends_with(".cHJvamVjdC3wn5CZ"));
    let longest = URL_SAFE_NO_PAD.encode([b'a'; MOST_SUBJECT_BYTES]);
    assert_eq!(
        read(&with(6, &longest))
            .unwrap()
            .subject
            .map(|subject| subject.len()),
        Some(MOST_SUBJECT_BYTES)
    );
    assert_eq!(
        kind(&with(
            6,
            &URL_SAFE_NO_PAD.encode([b'a'; MOST_SUBJECT_BYTES + 1])
        )),
        Kind::Malformed
    );
    assert_eq!(
        kind(&with(6, &URL_SAFE_NO_PAD.encode([0xff, 0xfe]))),
        Kind::Malformed
    );
}

#[test]
fn the_longest_token_of_the_form_is_read() {
    let mut parts = good();
    parts[1] = "k".repeat(MOST_NAME_BYTES);
    parts[2] = "p".repeat(MOST_NAME_BYTES);
    parts[3] = "99999913600".to_owned();
    parts[4] = MOST_SECOND.to_string();
    parts[6] = URL_SAFE_NO_PAD.encode([b'a'; MOST_SUBJECT_BYTES]);
    parts[7] = URL_SAFE_NO_PAD.encode([0; ED25519_BYTES]);
    let token = parts.join(".");
    assert_eq!(token.len(), 440);
    assert!(read(&token).is_ok());
}

#[test]
fn a_text_longer_than_a_token_is_read_from_is_refused_before_its_version() {
    let longest = format!("llt2.{}", "a".repeat(MOST_TOKEN_BYTES - 5));
    assert_eq!(kind(&longest), Kind::UnknownVersion);
    assert_eq!(kind(&format!("{longest}a")), Kind::Malformed);
}

#[test]
fn a_version_of_another_form_is_told_apart_from_a_text_that_is_no_token() {
    for version in ["llt2", "llt10", "llt0", "llt01"] {
        assert_eq!(kind(&with(0, version)), Kind::UnknownVersion, "{version}");
    }
    assert_eq!(kind("llt2"), Kind::UnknownVersion);
    for version in [
        "llt", "LLT1", "Llt1", "1", "v1", "x", "llt1x", "llt-1", "llt_1", "lt1", "",
    ] {
        assert_eq!(kind(&with(0, version)), Kind::Malformed, "{version}");
    }
    assert_eq!(kind(""), Kind::Malformed);
    assert_eq!(kind("nonsense"), Kind::Malformed);
}

#[test]
fn a_token_is_eight_parts() {
    let token = good().join(".");
    assert_eq!(kind(&format!("{token}.x")), Kind::Malformed);
    assert_eq!(kind(&good()[..7].join(".")), Kind::Malformed);
    assert_eq!(kind("llt1"), Kind::Malformed);
}

#[test]
fn a_key_id_and_a_purpose_are_names() {
    for at in [1, 2] {
        for name in ["a", "A-z_0", &"n".repeat(MOST_NAME_BYTES)] {
            assert!(read(&with(at, name)).is_ok(), "{name}");
        }
        for name in [
            "",
            "a+b",
            "a b",
            "é",
            "a/b",
            &"n".repeat(MOST_NAME_BYTES + 1),
        ] {
            assert_eq!(kind(&with(at, name)), Kind::Malformed, "{name}");
        }
    }
}

#[test]
fn a_time_is_whole_seconds_with_no_sign_and_no_leading_zero() {
    assert_eq!(read(&with(3, "1800000000")).unwrap().issued, 1_800_000_000);
    let mut parts = good();
    parts[3] = "0".to_owned();
    parts[4] = "1".to_owned();
    let parts = parts.join(".");
    assert_eq!(
        (read(&parts).unwrap().issued, read(&parts).unwrap().expires),
        (0, 1)
    );
    for time in [
        "01800000000",
        "+1800000000",
        "-1",
        "1e9",
        "",
        " 1",
        "999999999999",
    ] {
        assert_eq!(kind(&with(3, time)), Kind::Malformed, "{time}");
    }
}

#[test]
fn a_token_expires_after_it_is_issued_and_within_its_longest_life() {
    assert_eq!(kind(&with(4, "1800000000")), Kind::Malformed);
    assert_eq!(kind(&with(4, "1799999999")), Kind::Malformed);
    assert!(read(&with(4, "1800000001")).is_ok());
    let longest = 1_800_000_000 + MOST_LIFE_SECONDS;
    assert!(read(&with(4, &longest.to_string())).is_ok());
    assert_eq!(kind(&with(4, &(longest + 1).to_string())), Kind::Malformed);
    assert_eq!(MOST_LIFE.as_secs(), 400 * 86_400);
}

#[test]
fn each_base64url_part_is_written_the_one_way() {
    // The nonce is sixteen bytes, without padding, and with no bit set past
    // its last byte.
    for nonce in [
        "AAECAwQFBgcICQoLDA0ODx",
        "AAECAwQFBgcICQoLDA0ODw==",
        "AAECAwQFBgcICQoLDA0O",
        "AAECAwQFBgcICQoLDA0ODw0",
        "AAECAwQFBgcICQoLDA0OD+",
    ] {
        assert_eq!(kind(&with(5, nonce)), Kind::Malformed, "{nonce}");
    }
    assert_eq!(kind(&with(7, "")), Kind::Malformed);
    assert_eq!(
        kind(&with(7, &format!("{}=", "A".repeat(43)))),
        Kind::Malformed
    );
    assert_eq!(
        kind(&with(7, &format!("{}B", "A".repeat(42)))),
        Kind::Malformed
    );
    assert_eq!(kind(&with(6, "YQ=")), Kind::Malformed);
    // A signature of any length is read; the key says which it has to be.
    assert_eq!(read(&with(7, "AA")).unwrap().signature, vec![0]);
}

#[test]
fn a_name_and_a_version_are_told_by_their_bytes() {
    assert!(name("abc-DEF_123"));
    assert!(!name(""));
    assert!(versioned("llt1"));
    assert!(versioned("llt99"));
    assert!(!versioned("llt"));
    assert!(!versioned("llu1"));
    assert!(!versioned("v1"));
    assert_eq!(second("0"), Some(0));
    assert_eq!(second("99999999999"), Some(MOST_SECOND));
    assert_eq!(second("00"), None);
}
