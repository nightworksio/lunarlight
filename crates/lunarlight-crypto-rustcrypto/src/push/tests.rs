use lunarlight_crypto::AGREEMENT_PUBLIC_LENGTH;
use lunarlight_testkit::{FakeRandom, answered};

use super::*;
use crate::testing::{base64url, pure};

/// The message of RFC 8291, section 5.
const MESSAGE: &[u8] = b"When I grow up, I want to be a watermelon";

/// Its authentication secret, the browser's key pair, and the sender's
/// private key and salt.
const AUTH: &str = "BTBZMqHH6r4Tts7J_aSIgg";
const RECEIVER: &str = "q1dXpw3UpT5VOmu_cf_v6ih07Aems3njxI-JWgLcM94";
const RECEIVER_PUBLIC: &str =
    "BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4";
const SENDER: &str = "yfWPiYE-n46HLnH0KqZOF1fJJU3MYrct3AELtAQ-oRw";
const SALT: &str = "DGv6ra1nlYgDCS1FRnbzlw";

/// The body the section prints.
const SEALED: &str = concat!(
    "DGv6ra1nlYgDCS1FRnbzlwAAEABBBP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27ml",
    "mlMoZIIgDll6e3vCYLocInmYWAmS6TlzAC8wEqKK6PBru3jl7A_yl95bQpu6cVPT",
    "pK4Mqgkf1CXztLVBSt2Ks3oZwbuwXPXLWyouBWLVWGNWQexSgSxsj_Qulcy4a-fN",
);

/// RFC 8188, section 3.1: a response coded in one record of 4096 bytes.
const WALRUS_KEY: &str = "yqdlZ-tYemfogSmv7Ws5PQ";
const WALRUS_SALT: &str = "I1BsxtFttlv3u_Oo94xnmw";
const WALRUS: &str = "I1BsxtFttlv3u_Oo94xnmwAAEAAA-NAVub2qFgBEuQKRapoZu-IxkIva3MEB1PD-ly8Thjg";

/// RFC 8188, section 3.2: the same, in records of 25 bytes under the key id
/// `a1`, the first padded by one byte.
const RECORDS_KEY: &str = "BO3ZVPxUlnLORbVGMpbT1Q";
const RECORDS: &str = concat!(
    "uNCkWiNYzKTnBN9ji3-qWAAAABkCYTHOG8chz_gnvgOqdGYovxyjuqRyJFjEDyoF",
    "1Fvkj6hQPdPHI51OEUKEpgz3SsLWIqS_uA",
);

fn subscription() -> Subscription {
    Subscription::from_base64url(RECEIVER_PUBLIC, &Secret::named("AUTH", AUTH.to_owned())).unwrap()
}

fn receiver() -> AgreementPrivateKey {
    AgreementPrivateKey::new(&Secret::named("RECEIVER", base64url(RECEIVER))).unwrap()
}

fn auth() -> AuthSecret {
    subscription().auth().clone()
}

fn shared(written: &str) -> SharedKey {
    SharedKey::new(Secret::named("IKM", base64url(written))).unwrap()
}

/// An implementation that draws `drawn`, in order, and nothing more.
fn drawing(drawn: &[&str]) -> RustCrypto<FakeRandom> {
    RustCrypto::new(FakeRandom::of(
        drawn
            .iter()
            .flat_map(|written| base64url(written))
            .collect::<Vec<u8>>(),
    ))
}

#[test]
fn the_push_message_of_rfc_8291_is_sealed_byte_for_byte() {
    let sealed = drawing(&[SENDER, SALT])
        .sealed_push(&subscription(), MESSAGE, 0)
        .unwrap();
    assert_eq!(sealed, base64url(SEALED));
    let through = answered(drawing(&[SENDER, SALT]).seal_push(&subscription(), MESSAGE, 0));
    assert_eq!(through.unwrap().unwrap(), base64url(SEALED));
}

#[test]
fn the_push_message_of_rfc_8291_opens_for_its_browser_alone() {
    let crypto = RustCrypto::verifying();
    let opened = crypto
        .opened_push(&receiver(), &auth(), &base64url(SEALED))
        .unwrap();
    assert_eq!(opened.expose().as_slice(), MESSAGE);
    let through = answered(pure().open_push(&receiver(), &auth(), &base64url(SEALED)));
    assert_eq!(through.unwrap().unwrap().expose().as_slice(), MESSAGE);
    let unsealed = CryptoError::Unsealed {
        name: Some("RECEIVER".to_owned()),
    };
    let other = AuthSecret::new(&Secret::new(vec![1; 16])).unwrap();
    assert_eq!(
        crypto
            .opened_push(&receiver(), &other, &base64url(SEALED))
            .unwrap_err(),
        unsealed
    );
    let stranger = AgreementPrivateKey::new(&Secret::named("RECEIVER", vec![7; 32])).unwrap();
    assert_eq!(
        crypto
            .opened_push(&stranger, &auth(), &base64url(SEALED))
            .unwrap_err(),
        unsealed
    );
}

#[test]
fn a_push_message_that_was_changed_or_names_no_key_does_not_open() {
    let crypto = RustCrypto::verifying();
    let sealed = base64url(SEALED);
    let unsealed = CryptoError::Unsealed {
        name: Some("RECEIVER".to_owned()),
    };
    for at in [0, 15, 21, 60, 86, sealed.len() - 1] {
        let mut changed = sealed.clone();
        changed[at] ^= 1;
        assert_eq!(
            crypto
                .opened_push(&receiver(), &auth(), &changed)
                .unwrap_err(),
            unsealed,
            "{at}"
        );
    }
    // A record size larger than the record still holds it; one smaller
    // cuts it, and one below the least is none.
    let mut larger = sealed.clone();
    larger[16] = 1;
    assert_eq!(
        crypto
            .opened_push(&receiver(), &auth(), &larger)
            .unwrap()
            .expose()
            .as_slice(),
        MESSAGE
    );
    for record_size in [40_u32, 0] {
        let mut smaller = sealed.clone();
        smaller[16..20].copy_from_slice(&record_size.to_be_bytes());
        assert_eq!(
            crypto
                .opened_push(&receiver(), &auth(), &smaller)
                .unwrap_err(),
            unsealed
        );
    }
    // A key id that is no point, and one of another length.
    let mut short = sealed[..20].to_vec();
    short.push(64);
    short.extend_from_slice(&sealed[22..]);
    assert_eq!(
        crypto
            .opened_push(&receiver(), &auth(), &short)
            .unwrap_err(),
        unsealed
    );
    assert_eq!(
        crypto
            .opened_push(&receiver(), &auth(), &sealed[..20])
            .unwrap_err(),
        unsealed
    );
    let zero = AgreementPrivateKey::new(&Secret::named("RECEIVER", vec![0; 32])).unwrap();
    assert_eq!(
        crypto.opened_push(&zero, &auth(), &sealed).unwrap_err(),
        CryptoError::Refused {
            name: Some("RECEIVER".to_owned())
        }
    );
}

#[test]
fn a_push_message_is_padded_as_asked_and_opens_without_its_padding() {
    let pure = pure();
    let sealed = pure.sealed_push(&subscription(), b"wake", 100).unwrap();
    assert_eq!(sealed.len(), 86 + 4 + 1 + 100 + 16);
    assert_eq!(&sealed[16..20], &4096_u32.to_be_bytes());
    assert_eq!(usize::from(sealed[20]), AGREEMENT_PUBLIC_LENGTH);
    let opened = pure.opened_push(&receiver(), &auth(), &sealed).unwrap();
    assert_eq!(opened.expose().as_slice(), b"wake");
    let again = pure.sealed_push(&subscription(), b"wake", 100).unwrap();
    assert_ne!(again, sealed);
}

#[test]
fn a_push_message_past_what_a_push_service_takes_is_refused() {
    let pure = pure();
    let longest = vec![b'a'; MOST_PUSH_BYTES];
    let sealed = pure.sealed_push(&subscription(), &longest, 0).unwrap();
    assert_eq!(sealed.len(), 4096);
    assert_eq!(
        pure.opened_push(&receiver(), &auth(), &sealed)
            .unwrap()
            .expose(),
        &longest
    );
    let too_long = CryptoError::TooLong {
        limit: MOST_PUSH_BYTES,
    };
    assert_eq!(
        pure.sealed_push(&subscription(), &longest, 1).unwrap_err(),
        too_long
    );
    assert_eq!(
        pure.sealed_push(&subscription(), b"a", usize::MAX)
            .unwrap_err(),
        too_long
    );
}

#[test]
fn a_browser_key_off_the_curve_is_refused_and_no_bytes_seal_nothing() {
    let mut off = base64url(RECEIVER_PUBLIC);
    off[64] ^= 1;
    let to = Subscription::new(AgreementPublicKey::new(&off).unwrap(), auth());
    assert_eq!(
        pure().sealed_push(&to, b"x", 0).unwrap_err(),
        CryptoError::Refused { name: None }
    );
    let unsealable = CryptoError::Unsealable {
        name: Some("AUTH".to_owned()),
    };
    assert_eq!(
        drawing(&[])
            .sealed_push(&subscription(), b"x", 0)
            .unwrap_err(),
        unsealable
    );
    assert_eq!(
        drawing(&[SENDER])
            .sealed_push(&subscription(), b"x", 0)
            .unwrap_err(),
        unsealable
    );
}

/// 32 bytes past the curve's order are drawn again, and four such draws in
/// a row are a source that gives no scalar.
#[test]
fn a_scalar_outside_the_curve_is_drawn_again_four_times_at_most() {
    let past = "__________________________________________8";
    let again = drawing(&[past, past, past, SENDER, SALT])
        .sealed_push(&subscription(), MESSAGE, 0)
        .unwrap();
    assert_eq!(again, base64url(SEALED));
    assert_eq!(
        drawing(&[past, past, past, past, SENDER, SALT])
            .sealed_push(&subscription(), MESSAGE, 0)
            .unwrap_err(),
        CryptoError::Unsealable {
            name: Some("AUTH".to_owned())
        }
    );
}

#[test]
fn the_coded_response_of_rfc_8188_is_sealed_byte_for_byte_and_opens() {
    let crypto = drawing(&[WALRUS_SALT]);
    let sealed = crypto
        .sealed_coded(
            &shared(WALRUS_KEY),
            Coding::new(4096, b""),
            b"I am the walrus",
        )
        .unwrap();
    assert_eq!(sealed, base64url(WALRUS));
    let opened = RustCrypto::verifying()
        .opened_coded(&shared(WALRUS_KEY), &sealed)
        .unwrap();
    assert_eq!(opened.expose().as_slice(), b"I am the walrus");
    let through = answered(drawing(&[WALRUS_SALT]).seal_coded(
        &shared(WALRUS_KEY),
        Coding::new(4096, b""),
        b"I am the walrus",
    ));
    assert_eq!(through.unwrap().unwrap(), base64url(WALRUS));
    let through = answered(pure().open_coded(&shared(WALRUS_KEY), &base64url(WALRUS)));
    assert_eq!(
        through.unwrap().unwrap().expose().as_slice(),
        b"I am the walrus"
    );
}

#[test]
fn the_records_of_rfc_8188_open_padding_and_all() {
    let opened = RustCrypto::verifying()
        .opened_coded(&shared(RECORDS_KEY), &base64url(RECORDS))
        .unwrap();
    assert_eq!(opened.expose().as_slice(), b"I am the walrus");
    let unsealed = CryptoError::Unsealed {
        name: Some("IKM".to_owned()),
    };
    let records = base64url(RECORDS);
    // Without its last record, and with its records swapped.
    let cut = &records[..records.len() - 24];
    assert_eq!(
        RustCrypto::verifying()
            .opened_coded(&shared(RECORDS_KEY), cut)
            .unwrap_err(),
        unsealed
    );
    let mut swapped = records[..23].to_vec();
    swapped.extend_from_slice(&records[48..]);
    swapped.extend_from_slice(&records[23..48]);
    assert_eq!(
        RustCrypto::verifying()
            .opened_coded(&shared(RECORDS_KEY), &swapped)
            .unwrap_err(),
        unsealed
    );
}

#[test]
fn a_body_is_cut_into_full_records_and_opens_again() {
    let pure = pure();
    let key = shared(RECORDS_KEY);
    for length in [0, 1, 7, 8, 9, 16, 17, 100] {
        let plain: Vec<u8> = (0..length)
            .map(|byte| u8::try_from(byte % 251).unwrap())
            .collect();
        let sealed = pure
            .sealed_coded(&key, Coding::new(25, b"a1"), &plain)
            .unwrap();
        let records = plain.len().div_ceil(8).max(1);
        assert_eq!(sealed.len(), 23 + plain.len() + records * 17, "{length}");
        let opened = pure.opened_coded(&key, &sealed).unwrap();
        assert_eq!(opened.expose(), &plain, "{length}");
    }
}

#[test]
fn a_coding_that_cannot_be_written_seals_nothing() {
    let key = shared(RECORDS_KEY);
    // Refused as a coding before a byte is asked for, by a source with none.
    assert_eq!(
        drawing(&[])
            .sealed_coded(&key, Coding::new(17, b""), b"x")
            .unwrap_err(),
        CryptoError::Uncodable
    );
    assert_eq!(
        drawing(&[])
            .sealed_coded(&key, Coding::new(18, &[0; 256]), b"x")
            .unwrap_err(),
        CryptoError::Uncodable
    );
    assert_eq!(
        drawing(&[])
            .sealed_coded(&key, Coding::new(18, b""), b"x")
            .unwrap_err(),
        CryptoError::Unsealable {
            name: Some("IKM".to_owned()),
        }
    );
    let fewest = pure()
        .sealed_coded(&key, Coding::new(18, &[0; 255]), b"xy")
        .unwrap();
    assert_eq!(fewest.len(), 21 + 255 + 2 * 18);
    let opened = pure().opened_coded(&key, &fewest).unwrap();
    assert_eq!(opened.expose().as_slice(), b"xy");
}

/// A coding is refused before the salt is drawn, so the bytes drawn for it
/// are still there for the next.
#[test]
fn a_coding_that_cannot_be_written_draws_nothing() {
    let crypto = drawing(&[WALRUS_SALT]);
    for coding in [Coding::new(17, b""), Coding::new(4096, &[0; 256])] {
        assert!(
            crypto
                .sealed_coded(&shared(WALRUS_KEY), coding, b"I am the walrus")
                .is_err()
        );
    }
    let sealed = crypto
        .sealed_coded(
            &shared(WALRUS_KEY),
            Coding::new(4096, b""),
            b"I am the walrus",
        )
        .unwrap();
    assert_eq!(sealed, base64url(WALRUS));
}

/// Records sealed as given, delimiters and all, under the keys of `salt`.
fn records(key: &SharedKey, record_size: u32, parts: &[&[u8]]) -> Vec<u8> {
    let salt = [9; SALT_LENGTH];
    let keys = Keys::derived(&salt, key.secret().expose()).unwrap();
    let mut out = salt.to_vec();
    out.extend_from_slice(&record_size.to_be_bytes());
    out.push(0);
    for (number, part) in parts.iter().enumerate() {
        let mut record = part.to_vec();
        let tag = keys
            .cipher
            .encrypt_inout_detached(
                &keys.nonce(number).into(),
                &[],
                InOutBuf::from(record.as_mut_slice()),
            )
            .unwrap();
        out.extend_from_slice(&record);
        out.extend_from_slice(&tag);
    }
    out
}

#[test]
fn a_record_opens_only_with_the_delimiter_its_place_asks_for() {
    let key = shared(RECORDS_KEY);
    let open = |sealed: &[u8]| {
        RustCrypto::verifying()
            .opened_coded(&key, sealed)
            .map(|opened| opened.expose().clone())
    };
    assert_eq!(
        open(&records(&key, 20, &[b"ab\x02\x00"])),
        Ok(b"ab".to_vec())
    );
    assert_eq!(
        open(&records(&key, 20, &[b"ab\x01\x00", b"c\x02"])),
        Ok(b"abc".to_vec())
    );
    let unsealed = Err(CryptoError::Unsealed {
        name: Some("IKM".to_owned()),
    });
    // The last record ended as one that is not, and the reverse.
    assert_eq!(open(&records(&key, 20, &[b"ab\x01"])), unsealed);
    assert_eq!(
        open(&records(&key, 20, &[b"ab\x02\x00", b"c\x02"])),
        unsealed
    );
    // A record of zeros alone, a delimiter of another value, no record.
    assert_eq!(open(&records(&key, 20, &[b"\x00\x00"])), unsealed);
    assert_eq!(open(&records(&key, 20, &[b"ab\x03"])), unsealed);
    assert_eq!(open(&records(&key, 20, &[])), unsealed);
    // A record that is only a tag, and a record size below the least.
    assert_eq!(open(&records(&key, 20, &[b""])), unsealed);
    assert_eq!(open(&records(&key, 17, &[b"a\x02"])), unsealed);
}

#[test]
fn the_nonce_of_a_record_counts_in_its_last_bytes() {
    let keys = Keys::derived(&[0; SALT_LENGTH], b"keying").unwrap();
    let first = keys.nonce(0);
    let second = keys.nonce(1);
    let far = keys.nonce(0x0102);
    assert_eq!(first[..11], second[..11]);
    assert_eq!(first[11] ^ second[11], 1);
    assert_eq!((first[10] ^ far[10], first[11] ^ far[11]), (1, 2));
    assert_eq!(first[..4], keys.nonce(usize::MAX)[..4]);
}

/// The callers refuse a coding and a padding that cannot be written before
/// they code, and the coding refuses them again on its own: a record size
/// below the least would leave no room in a record for a byte of the body,
/// and padding past the last record would write a record longer than its
/// header says.
#[test]
fn a_coding_refuses_what_its_records_cannot_hold() {
    let keys = Keys::derived(&[0; SALT_LENGTH], b"keying").unwrap();
    let salt = [0; SALT_LENGTH];
    let fewest = coded(&keys, &salt, Coding::new(18, b""), b"x", 0).unwrap();
    assert_eq!(fewest.len(), 21 + 18);
    assert_eq!(coded(&keys, &salt, Coding::new(17, b""), b"x", 0), None);
    assert_eq!(
        coded(&keys, &salt, Coding::new(18, &[0; 256]), b"x", 0),
        None
    );
    // The last record of 18 bytes holds a byte of the body and its
    // delimiter: an empty body leaves room for one byte of padding.
    assert!(coded(&keys, &salt, Coding::new(18, b""), b"", 1).is_some());
    assert_eq!(coded(&keys, &salt, Coding::new(18, b""), b"", 2), None);
    assert_eq!(coded(&keys, &salt, Coding::new(18, b""), b"x", 1), None);
    assert_eq!(
        coded(&keys, &salt, Coding::new(18, b""), b"x", usize::MAX),
        None
    );
}
