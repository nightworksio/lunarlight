use lunarlight_encoding::decode_base64;
use serde_json::Value;

use super::*;
use crate::testing::STAMPED;

/// The timestamp of the published bundle, as it is written.
fn published() -> Vec<u8> {
    let bundle: Value = serde_json::from_str(STAMPED).unwrap();
    let data = &bundle["verificationMaterial"]["timestampVerificationData"];
    let written = data["rfc3161Timestamps"][0]["signedTimestamp"].as_str();
    decode_base64(written.unwrap()).unwrap()
}

#[test]
fn a_published_timestamp_is_read_and_none_with_a_byte_more_or_less() {
    let response = published();
    let token = Token::read(&response).unwrap();
    // It signs which certificate is its own, as the authority's do.
    assert_eq!(token.named.len(), 1);
    assert_eq!(token.named[0].0, Hash::Sha256);
    let more = [response.as_slice(), &[0]].concat();
    assert!(Token::read(&more).is_none());
    for length in 0..response.len() {
        assert!(Token::read(&response[..length]).is_none(), "{length}");
    }
}

#[test]
fn a_token_is_signed_data_and_nothing_else() {
    let mut response = published();
    let at = response
        .windows(SIGNED_DATA.len())
        .position(|window| window == SIGNED_DATA)
        .unwrap();
    // `id-data`, what is signed by nobody.
    response[at + SIGNED_DATA.len() - 1] = 1;
    assert!(Token::read(&response).is_none());
}

#[test]
fn a_moment_is_fourteen_digits_a_fraction_and_utc() {
    let at = |text: &str| moment(text.as_bytes()).map(|at| at.to_string());
    assert_eq!(
        at("20260301120105Z").as_deref(),
        Some("2026-03-01T12:01:05Z")
    );
    assert_eq!(
        at("20260301120105.25Z").as_deref(),
        Some("2026-03-01T12:01:05.25Z")
    );
    for refused in [
        "20260301120105",
        "20260301120105+0100",
        "2026030112010Z",
        "20261301120105Z",
        "2026030112 105Z",
        "20260301120105.Z",
        "20260301120105xZ",
        "",
    ] {
        assert_eq!(at(refused), None, "{refused}");
    }
    assert_eq!(moment(b"\xff"), None);
}

#[test]
fn a_hash_is_one_of_sha2s() {
    let named = |number: u8| {
        let oid = [&SHA2[..], &[number]].concat();
        hash(&der::write(Tag::OID, &[&oid]))
    };
    assert_eq!(named(1), Some(Hash::Sha256));
    assert_eq!(named(2), Some(Hash::Sha384));
    assert_eq!(named(3), Some(Hash::Sha512));
    assert_eq!(named(4), None);
    // SHA-1, `1.3.14.3.2.26`.
    let sha1 = der::write(Tag::OID, &[&[0x2b, 0x0e, 0x03, 0x02, 0x1a]]);
    assert_eq!(hash(&sha1), None);
}

#[test]
fn an_attribute_is_there_once_with_one_value() {
    let value = |byte: u8| der::write(Tag::OCTET_STRING, &[&[byte]]);
    let attribute_of = |kind: &[u8], values: &[&[u8]]| {
        let kind = der::write(Tag::OID, &[kind]);
        let values = der::write(Tag::SET, values);
        der::write(Tag::SEQUENCE, &[&kind, &values])
    };
    let one = attribute_of(&MESSAGE_DIGEST, &[&value(1)]);
    let other = attribute_of(&CONTENT_TYPE, &[&value(2)]);
    let both = [other.as_slice(), &one].concat();
    assert_eq!(attribute(&both, &MESSAGE_DIGEST), Some(value(1).as_slice()));
    assert_eq!(attribute(&both, &CONTENT_TYPE), Some(value(2).as_slice()));
    assert_eq!(attribute(&other, &MESSAGE_DIGEST), None);

    let twice = [one.as_slice(), &one].concat();
    assert_eq!(attribute(&twice, &MESSAGE_DIGEST), None);
    let two = attribute_of(&MESSAGE_DIGEST, &[&value(1), &value(2)]);
    assert_eq!(attribute(&two, &MESSAGE_DIGEST), None);
    let empty = attribute_of(&MESSAGE_DIGEST, &[]);
    assert_eq!(attribute(&empty, &MESSAGE_DIGEST), None);
}

#[test]
fn a_token_holds_no_more_certificates_than_the_bound() {
    // Another kind of certificate, `[1]`, which is passed over.
    let other = der::write(Tag::explicit(1), &[]);
    let held = |count: usize| certificates(&other.repeat(count));
    assert_eq!(held(0), Some(Vec::new()));
    assert_eq!(held(MOST_TOKEN_CERTIFICATES), Some(Vec::new()));
    assert_eq!(held(MOST_TOKEN_CERTIFICATES + 1), None);
}

#[test]
fn a_negative_serial_names_no_certificate() {
    // The integer -1 and the integer 255 end in the same byte.
    let named = |written: &[u8]| Reader::new(written).unsigned().map(<[u8]>::to_vec);
    assert_eq!(named(&[0x02, 0x01, 0xff]), None);
    assert_eq!(named(&[0x02, 0x02, 0x00, 0xff]), Some(vec![0xff]));
}
