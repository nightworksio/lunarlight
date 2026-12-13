use super::*;
use crate::testing::finished;

const PLAIN: &[u8] = b"wake";

/// The bytes of a coded body's header before its key id: the salt, the
/// record size and the key id's length.
const HEADER: usize = SALT_LENGTH + 5;

fn agreement_key(byte: u8) -> AgreementPrivateKey {
    AgreementPrivateKey::new(&Secret::named("ECDH", vec![byte; 32])).unwrap()
}

fn auth(byte: u8) -> AuthSecret {
    AuthSecret::new(&Secret::named("AUTH", vec![byte; 16])).unwrap()
}

fn shared(byte: u8) -> SharedKey {
    SharedKey::new(Secret::named("IKM", vec![byte; 16])).unwrap()
}

#[test]
fn two_keys_agree_one_secret_whichever_side_asks() {
    let crypto = FakeCrypto::new();
    let (one, other) = (agreement_key(1), agreement_key(2));
    let one_public = finished(crypto.agreement_public(&one)).unwrap();
    let other_public = finished(crypto.agreement_public(&other)).unwrap();
    assert_eq!(
        one_public,
        finished(crypto.agreement_public(&agreement_key(1))).unwrap()
    );
    assert_ne!(one_public, other_public);
    assert_eq!(one_public.as_bytes()[0], UNCOMPRESSED);
    let ours = finished(crypto.agree(&one, &other_public)).unwrap();
    let theirs = finished(crypto.agree(&other, &one_public)).unwrap();
    assert_eq!(ours.expose(), theirs.expose());
    let third = finished(crypto.agreement_public(&agreement_key(3))).unwrap();
    assert_ne!(
        finished(crypto.agree(&one, &third)).unwrap().expose(),
        ours.expose()
    );
}

/// A scalar the port refuses needs no curve to be told, so the fake
/// refuses it too, naming the key, wherever the key is used.
#[test]
fn a_scalar_that_is_zero_or_not_below_the_order_is_refused() {
    let crypto = FakeCrypto::new();
    let refused = CryptoError::Refused {
        name: Some("ECDH".to_owned()),
    };
    let mut last = ORDER;
    last[31] -= 1;
    let key = |scalar: [u8; 32]| {
        AgreementPrivateKey::new(&Secret::named("ECDH", scalar.to_vec())).unwrap()
    };
    let other = finished(crypto.agreement_public(&agreement_key(2))).unwrap();
    for scalar in [[0; 32], ORDER, [0xff; 32]] {
        let key = key(scalar);
        assert_eq!(
            finished(crypto.agreement_public(&key)).unwrap_err(),
            refused
        );
        assert_eq!(finished(crypto.agree(&key, &other)).unwrap_err(), refused);
        assert_eq!(
            finished(crypto.open_push(&key, &auth(7), &[0; 120])).unwrap_err(),
            refused
        );
    }
    assert!(finished(crypto.agreement_public(&key(last))).is_ok());
    let mut one = [0; 32];
    one[31] = 1;
    assert!(finished(crypto.agreement_public(&key(one))).is_ok());
}

#[test]
fn a_push_message_opens_for_its_browser_alone_and_without_its_padding() {
    let crypto = FakeCrypto::new();
    let browser = agreement_key(1);
    let to = Subscription::new(
        finished(crypto.agreement_public(&browser)).unwrap(),
        auth(7),
    );
    let sealed = finished(crypto.seal_push(&to, PLAIN, 10)).unwrap();
    assert_eq!(
        sealed.len(),
        HEADER + AGREEMENT_PUBLIC_LENGTH + TAG_LENGTH + PLAIN.len() + 1 + 10
    );
    assert_eq!(sealed.get(SALT_LENGTH - 1), Some(&1));
    assert_eq!(
        sealed.get(SALT_LENGTH..HEADER),
        Some([0, 0, 16, 0, 65].as_slice())
    );
    assert!(!sealed.windows(PLAIN.len()).any(|window| window == PLAIN));
    let open = |key: &AgreementPrivateKey, secret: &AuthSecret, sealed: &[u8]| {
        finished(crypto.open_push(key, secret, sealed)).map(|opened| opened.expose().clone())
    };
    assert_eq!(open(&browser, &auth(7), &sealed), Ok(PLAIN.to_vec()));
    let refused = Err(CryptoError::Unsealed {
        name: Some("ECDH".to_owned()),
    });
    assert_eq!(open(&agreement_key(2), &auth(7), &sealed), refused);
    assert_eq!(open(&browser, &auth(8), &sealed), refused);
    for at in [0, SALT_LENGTH, HEADER, HEADER + 70, sealed.len() - 1] {
        let mut changed = sealed.clone();
        changed[at] ^= 1;
        assert_eq!(open(&browser, &auth(7), &changed), refused, "{at}");
    }
    assert_eq!(open(&browser, &auth(7), &sealed[..HEADER - 1]), refused);
    assert_eq!(open(&browser, &auth(7), &sealed[..HEADER + 10]), refused);
    assert_eq!(open(&browser, &auth(7), &sealed[..HEADER + 70]), refused);
    let again = finished(crypto.seal_push(&to, PLAIN, 0)).unwrap();
    assert_eq!(again.get(SALT_LENGTH - 1), Some(&2));
    assert_eq!(open(&browser, &auth(7), &again), Ok(PLAIN.to_vec()));
}

#[test]
fn a_push_message_past_what_a_push_service_takes_is_refused() {
    let crypto = FakeCrypto::new();
    let to = Subscription::new(
        finished(crypto.agreement_public(&agreement_key(1))).unwrap(),
        auth(7),
    );
    let too_long = Err(CryptoError::TooLong {
        limit: MOST_PUSH_BYTES,
    });
    assert_eq!(
        finished(crypto.seal_push(&to, &[1; MOST_PUSH_BYTES], 1)),
        too_long
    );
    assert_eq!(finished(crypto.seal_push(&to, PLAIN, usize::MAX)), too_long);
    assert!(finished(crypto.seal_push(&to, &[1; MOST_PUSH_BYTES], 0)).is_ok());
}

#[test]
fn a_coded_body_opens_under_its_key_alone_and_unchanged() {
    let crypto = FakeCrypto::new();
    let sealed = finished(crypto.seal_coded(&shared(1), Coding::new(25, b"a1"), PLAIN)).unwrap();
    assert_eq!(
        sealed.get(SALT_LENGTH..HEADER + 2),
        Some([0, 0, 0, 25, 2, b'a', b'1'].as_slice())
    );
    let open = |key: &SharedKey, sealed: &[u8]| {
        finished(crypto.open_coded(key, sealed)).map(|opened| opened.expose().clone())
    };
    assert_eq!(open(&shared(1), &sealed), Ok(PLAIN.to_vec()));
    let refused = Err(CryptoError::Unsealed {
        name: Some("IKM".to_owned()),
    });
    assert_eq!(open(&shared(2), &sealed), refused);
    for at in [0, SALT_LENGTH + 3, HEADER, sealed.len() - 1] {
        let mut changed = sealed.clone();
        changed[at] ^= 1;
        assert_eq!(open(&shared(1), &changed), refused, "{at}");
    }
    assert_eq!(
        finished(crypto.seal_coded(&shared(1), Coding::new(17, b""), PLAIN)),
        Err(CryptoError::Uncodable)
    );
    assert_eq!(
        finished(crypto.seal_coded(&shared(1), Coding::new(18, &[0; 256]), PLAIN)),
        Err(CryptoError::Uncodable)
    );
    // A coding refused counts no salt: the next body's is the second.
    let next = finished(crypto.seal_coded(&shared(1), Coding::new(25, b""), PLAIN)).unwrap();
    assert_eq!(next.get(SALT_LENGTH - 1), Some(&2));
}

/// Laid over what was not coded here, the mask leaves no delimiter, or one
/// of another value, and nothing opens.
#[test]
fn a_body_whose_delimiter_is_not_the_last_does_not_open() {
    let keying = [1; 16];
    let salt = [0; SALT_LENGTH];
    let mut header = salt.to_vec();
    header.extend(25_u32.to_be_bytes());
    header.push(0);
    for body in [b"ab\x01".as_slice(), b"\0\0"] {
        let hidden = masked(body, &coded_mask(&keying, &salt, body.len()));
        let mut sealed = header.clone();
        sealed.extend(coded_tag(&keying, &header, &hidden));
        sealed.extend(hidden);
        assert_eq!(opened(&sealed, |_| Some(keying.to_vec())), None);
    }
}

#[test]
fn each_call_that_is_told_to_fail_fails_once_and_does_nothing() {
    let crypto = FakeCrypto::new();
    let key = agreement_key(1);
    let told = CryptoError::Refused { name: None };
    crypto.fail_next(told.clone());
    assert_eq!(finished(crypto.agreement_public(&key)), Err(told.clone()));
    let public = finished(crypto.agreement_public(&key)).unwrap();
    crypto.fail_next(told.clone());
    assert_eq!(
        finished(crypto.agree(&key, &public)).map(|secret| *secret.expose()),
        Err(told.clone())
    );
    let to = Subscription::new(public, auth(7));
    crypto.fail_next(told.clone());
    assert_eq!(finished(crypto.seal_push(&to, PLAIN, 0)), Err(told.clone()));
    let sealed = finished(crypto.seal_push(&to, PLAIN, 0)).unwrap();
    assert_eq!(
        sealed.get(SALT_LENGTH - 1),
        Some(&1),
        "a seal that failed counted nothing"
    );
    crypto.fail_next(told.clone());
    assert_eq!(
        finished(crypto.open_push(&key, &auth(7), &sealed)).map(|opened| opened.expose().clone()),
        Err(told.clone())
    );
    crypto.fail_next(told.clone());
    assert_eq!(
        finished(crypto.seal_coded(&shared(1), Coding::new(18, b""), PLAIN)),
        Err(told.clone())
    );
    let coded = finished(crypto.seal_coded(&shared(1), Coding::new(18, b""), PLAIN)).unwrap();
    crypto.fail_next(told.clone());
    assert_eq!(
        finished(crypto.open_coded(&shared(1), &coded)).map(|opened| opened.expose().clone()),
        Err(told)
    );
    assert_eq!(
        finished(crypto.open_coded(&shared(1), &coded))
            .unwrap()
            .expose(),
        PLAIN
    );
}
