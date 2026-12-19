use super::*;
use crate::public::Material;
use crate::testing::{
    EC_PKCS8, EC_SEC1, EC_SPKI, ED_PKCS8, ED_SPKI, RFC8410_PRIVATE, RFC8410_PRIVATE_V2,
    RFC8410_PUBLIC, RSA_PKCS1, RSA_PKCS8, RSA_SPKI, armoured, armoured_secret, base64,
};

fn reason<T: fmt::Debug>(answer: Result<T, KeyError>) -> Reason {
    answer.unwrap_err().reason()
}

fn pkcs8(der: &[u8]) -> Result<PrivateKey, KeyError> {
    PrivateKey::from_pkcs8(Secret::new(der.to_vec()))
}

#[test]
fn a_pkcs8_key_of_each_kind_is_read_and_kept_as_it_was_written() {
    for (body, kind) in [
        (RSA_PKCS8, KeyKind::Rsa),
        (EC_PKCS8, KeyKind::Ec(Curve::P256)),
        (ED_PKCS8, KeyKind::Ed25519),
        (RFC8410_PRIVATE, KeyKind::Ed25519),
        (RFC8410_PRIVATE_V2, KeyKind::Ed25519),
    ] {
        let key = PrivateKey::from_pem(&armoured_secret("KEY", "PRIVATE KEY", body)).unwrap();
        assert_eq!(key.kind(), kind);
        assert_eq!(key.name(), Some("KEY"));
        assert_eq!(*key.pkcs8_der().expose(), base64(body));
        assert_eq!(key.pkcs8_der().name(), Some("KEY"));
        let from_der = pkcs8(&base64(body)).unwrap();
        assert_eq!((from_der.kind(), from_der.name()), (kind, None));
    }
}

#[test]
fn an_rsa_key_handed_out_as_pkcs1_is_written_into_the_pkcs8_openssl_writes() {
    let key = PrivateKey::from_pem(&armoured_secret("APP", "RSA PRIVATE KEY", RSA_PKCS1)).unwrap();
    assert_eq!(key.kind(), KeyKind::Rsa);
    assert_eq!(key.name(), Some("APP"));
    assert_eq!(*key.pkcs8_der().expose(), base64(RSA_PKCS8));
    let held = key.pkcs8_der().expose();
    assert_eq!(held.capacity(), held.len(), "written once, at its size");
    let from_der = PrivateKey::from_pkcs1(&Secret::named("DER", base64(RSA_PKCS1))).unwrap();
    assert_eq!(*from_der.pkcs8_der().expose(), base64(RSA_PKCS8));
    assert_eq!(from_der.name(), Some("DER"));
}

#[test]
fn an_ec_key_that_names_its_curve_inside_is_read() {
    let sec1 = base64(EC_SEC1);
    let algorithm = der::write_held(SEQUENCE, &[&oid(der::EC_PUBLIC_KEY), &oid(der::P256)]);
    assert_eq!(
        pkcs8(&wrap(&algorithm, &sec1)).unwrap().kind(),
        KeyKind::Ec(Curve::P256)
    );
    let other = der::write_held(SEQUENCE, &[&oid(der::EC_PUBLIC_KEY), &oid(der::P384)]);
    assert_eq!(reason(pkcs8(&wrap(&other, &sec1))), Reason::Invalid);
}

#[test]
fn a_key_is_written_back_as_the_pkcs8_pem_it_was_read_from() {
    let key = PrivateKey::from_pem(&armoured_secret("KEY", "PRIVATE KEY", EC_PKCS8)).unwrap();
    let pem = key.to_pem();
    assert_eq!(pem.name(), Some("KEY"));
    assert_eq!(*pem.expose(), armoured("PRIVATE KEY", EC_PKCS8));
    assert_eq!(pem.expose().capacity(), pem.expose().len());
    let unnamed = pkcs8(&base64(ED_PKCS8)).unwrap().to_pem();
    assert_eq!(unnamed.name(), None);
    assert_eq!(*unnamed.expose(), armoured("PRIVATE KEY", ED_PKCS8));
}

#[test]
fn no_byte_of_a_private_key_is_shown() {
    let key = PrivateKey::from_pem(&armoured_secret("ACTOR_KEY", "PRIVATE KEY", ED_PKCS8)).unwrap();
    assert_eq!(
        format!("{key:?}"),
        "PrivateKey { kind: Ed25519, der: [REDACTED:ACTOR_KEY] }"
    );
    assert_eq!(key.to_string(), "[REDACTED:ACTOR_KEY]");
    assert_eq!(pkcs8(&base64(ED_PKCS8)).unwrap().to_string(), "[REDACTED]");
    let shared = SharedKey::from_text(&Secret::named("HOOK", "hunter2".to_owned())).unwrap();
    assert_eq!(format!("{shared:?}"), "SharedKey([REDACTED:HOOK])");
    assert_eq!(shared.to_string(), "[REDACTED:HOOK]");
    let signing = SigningKey::from(&key);
    assert!(!format!("{signing:?}").contains("hunter2"));
}

#[test]
fn a_block_that_is_not_a_private_key_is_refused_by_the_secret_s_name() {
    let refused =
        |text: &str| PrivateKey::from_pem(&Secret::named("KEY", text.to_owned())).unwrap_err();
    let error = refused(&armoured("PUBLIC KEY", "AAEC"));
    assert_eq!(
        (error.reason(), error.name()),
        (Reason::Armour, Some("KEY"))
    );
    assert_eq!(refused("not a key").reason(), Reason::Armour);
    assert_eq!(
        refused(&armoured("ENCRYPTED PRIVATE KEY", "AAEC")).reason(),
        Reason::Armour
    );
    let error = refused(&armoured("PRIVATE KEY", "AAEC"));
    assert_eq!(
        (error.reason(), error.name()),
        (Reason::Encoding, Some("KEY"))
    );
    let error = refused(&armoured("RSA PRIVATE KEY", "AAEC"));
    assert_eq!(
        (error.reason(), error.name()),
        (Reason::Encoding, Some("KEY"))
    );
    let error = refused(&" ".repeat(MOST_TEXT_BYTES + 1));
    assert_eq!(
        (error.reason(), error.name()),
        (Reason::TooLarge, Some("KEY"))
    );
}

#[test]
fn a_der_key_that_cannot_be_read_names_its_secret() {
    let error = PrivateKey::from_pkcs8(Secret::named("KEY", vec![0x30, 0])).unwrap_err();
    assert_eq!(
        (error.reason(), error.name()),
        (Reason::Encoding, Some("KEY"))
    );
    let error = PrivateKey::from_pkcs1(&Secret::named("KEY", vec![0x30, 0])).unwrap_err();
    assert_eq!(
        (error.reason(), error.name()),
        (Reason::Encoding, Some("KEY"))
    );
}

/// A PKCS#8 key of `version`, `algorithm` and `key`, and `rest` after.
fn info(version: u8, algorithm: &[u8], key: &[u8], rest: &[&[u8]]) -> Vec<u8> {
    let version = [0x02, 1, version];
    let mut parts: Vec<&[u8]> = vec![&version];
    parts.push(algorithm);
    let key = der::write_held(OCTET_STRING, &[key]);
    parts.push(&key);
    parts.extend(rest);
    der::write_held(SEQUENCE, &parts).to_vec()
}

/// The Ed25519 `AlgorithmIdentifier`, and a seed as RFC 8410 writes it.
fn ed25519() -> (Zeroizing<Vec<u8>>, Zeroizing<Vec<u8>>) {
    (
        der::write_held(SEQUENCE, &[&oid(der::ED25519)]),
        der::write_held(OCTET_STRING, &[&[7; 32]]),
    )
}

#[test]
fn a_version_1_key_may_carry_its_public_key_either_way_it_is_tagged() {
    let (algorithm, seed) = ed25519();
    let public = der::write_held(BIT_STRING, &[&[0], &[9; 32]]);
    let attributes = der::write_held(CONTEXT_0, &[&der::write_held(SEQUENCE, &[])]);
    let mut implicit = der::write_held(BIT_STRING, &[&[0], &[9; 32]]);
    implicit[0] = 0x81;
    let wrapped = der::write_held(CONTEXT_1, &[&public]);
    for rest in [
        vec![],
        vec![implicit.as_slice()],
        vec![wrapped.as_slice()],
        vec![attributes.as_slice(), implicit.as_slice()],
        vec![attributes.as_slice()],
    ] {
        assert!(
            pkcs8(&info(1, &algorithm, &seed, &rest)).is_ok(),
            "{rest:02x?}"
        );
    }
    assert!(pkcs8(&info(0, &algorithm, &seed, &[&attributes])).is_ok());
    for (version, rest) in [
        (0, vec![implicit.as_slice()]),
        (0, vec![wrapped.as_slice()]),
        (1, vec![implicit.as_slice(), attributes.as_slice()]),
        (1, vec![implicit.as_slice(), implicit.as_slice()]),
        (2, vec![]),
    ] {
        assert_eq!(
            reason(pkcs8(&info(version, &algorithm, &seed, &rest))),
            Reason::Encoding,
            "{version} {rest:02x?}"
        );
    }
}

#[test]
fn a_pkcs8_key_that_is_not_one_of_these_is_refused() {
    let (algorithm, seed) = ed25519();
    let rsa = rsa_algorithm();
    let pss = der::write_held(
        SEQUENCE,
        &[&oid(&[
            0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x0a,
        ])],
    );
    let ec_unknown = der::write_held(
        SEQUENCE,
        &[
            &oid(der::EC_PUBLIC_KEY),
            &oid(&[0x2b, 0x81, 0x04, 0x00, 0x23]),
        ],
    );
    let ec_bare = der::write_held(SEQUENCE, &[&oid(der::EC_PUBLIC_KEY)]);
    let ec_extra = der::write_held(
        SEQUENCE,
        &[&oid(der::EC_PUBLIC_KEY), &oid(der::P256), &[0x05, 0]],
    );
    let ed_with_null = der::write_held(SEQUENCE, &[&oid(der::ED25519), &[0x05, 0]]);
    let rsa_with_value = der::write_held(SEQUENCE, &[&oid(der::RSA_ENCRYPTION), &[0x05, 1, 0]]);
    let rsa_bare = der::write_held(SEQUENCE, &[&oid(der::RSA_ENCRYPTION)]);
    let pkcs1 = base64(RSA_PKCS1);
    let cases = [
        (info(0, &pss, &seed, &[]), Reason::Unsupported),
        (info(0, &ec_unknown, &seed, &[]), Reason::Unsupported),
        (info(0, &ec_bare, &seed, &[]), Reason::Encoding),
        (info(0, &ec_extra, &seed, &[]), Reason::Encoding),
        (info(0, &ed_with_null, &seed, &[]), Reason::Encoding),
        (info(0, &rsa_with_value, &pkcs1, &[]), Reason::Encoding),
        (
            info(0, &der::write_held(SEQUENCE, &[]), &seed, &[]),
            Reason::Encoding,
        ),
        (
            info(
                0,
                &algorithm,
                &der::write_held(OCTET_STRING, &[&[7; 31]]),
                &[],
            ),
            Reason::Invalid,
        ),
        (
            info(
                0,
                &algorithm,
                &der::write_held(OCTET_STRING, &[&[7; 33]]),
                &[],
            ),
            Reason::Invalid,
        ),
        (info(0, &algorithm, &[7; 32], &[]), Reason::Encoding),
        (
            info(0, &algorithm, &[&seed[..], &[0]].concat(), &[]),
            Reason::Encoding,
        ),
        (info(0, &algorithm, &seed, &[&[0x05, 0]]), Reason::Encoding),
        (info(0x80, &algorithm, &seed, &[]), Reason::Encoding),
        (vec![0; MOST_KEY_BYTES], Reason::Encoding),
        (vec![0; MOST_KEY_BYTES + 1], Reason::TooLarge),
    ];
    for (der, refused) in cases {
        assert_eq!(reason(pkcs8(&der)), refused, "{der:02x?}");
    }
    assert!(pkcs8(&info(0, &rsa_bare, &pkcs1, &[])).is_ok());
    assert!(pkcs8(&info(0, &rsa, &pkcs1, &[])).is_ok());
    let no_key = der::write_held(SEQUENCE, &[&[0x02, 1, 0], &algorithm]);
    assert_eq!(reason(pkcs8(&no_key)), Reason::Encoding);
    let no_algorithm = der::write_held(SEQUENCE, &[&[0x02, 1, 0]]);
    assert_eq!(reason(pkcs8(&no_algorithm)), Reason::Encoding);
}

/// A PKCS#1 key of `version` and `numbers`.
fn pkcs1(version: u8, numbers: &[&[u8]]) -> Vec<u8> {
    let integers: Vec<Zeroizing<Vec<u8>>> = numbers
        .iter()
        .map(|number| der::integer_held(number))
        .collect();
    let version = [0x02, 1, version];
    let mut parts: Vec<&[u8]> = vec![&version];
    parts.extend(integers.iter().map(|integer| integer.as_slice()));
    der::write_held(SEQUENCE, &parts).to_vec()
}

#[test]
fn an_rsa_key_of_two_primes_and_eight_numbers_is_read_and_no_other() {
    let read = |der: Vec<u8>| PrivateKey::from_pkcs1(&Secret::new(der));
    let eight: [&[u8]; 8] = [&[0xc5, 1], &[3], &[5], &[7], &[11], &[13], &[17], &[19]];
    assert_eq!(read(pkcs1(0, &eight)).unwrap().kind(), KeyKind::Rsa);
    assert_eq!(reason(read(pkcs1(1, &eight))), Reason::Unsupported);
    assert_eq!(reason(read(pkcs1(2, &eight))), Reason::Encoding);
    assert_eq!(reason(read(pkcs1(0, &eight[..7]))), Reason::Encoding);
    assert_eq!(
        reason(read(pkcs1(0, &[&eight[..], &[&[23]]].concat()))),
        Reason::Encoding
    );
    assert_eq!(
        reason(read(pkcs1(
            0,
            &[&[0], &[3], &[5], &[7], &[11], &[13], &[17], &[19]]
        ))),
        Reason::Invalid
    );
    let long = vec![0xff; MOST_RSA_BYTES + 1];
    let numbers: [&[u8]; 8] = [&long, &[3], &[5], &[7], &[11], &[13], &[17], &[19]];
    assert_eq!(reason(read(pkcs1(0, &numbers))), Reason::TooLarge);
    assert_eq!(reason(read(vec![0; MOST_KEY_BYTES])), Reason::Encoding);
    assert_eq!(reason(read(vec![0; MOST_KEY_BYTES + 1])), Reason::TooLarge);
    assert_eq!(reason(read(vec![0x30, 0x03, 0x02, 0x01])), Reason::Encoding);
    assert_eq!(reason(read(vec![0x30, 0x00])), Reason::Encoding);
}

#[test]
fn the_numbers_of_an_rsa_key_are_written_as_pkcs1_then_pkcs8() {
    let numbers: [&[u8]; 8] = [
        &[0, 0xc5, 1],
        &[3],
        &[5],
        &[7],
        &[11],
        &[13],
        &[17],
        &[0x80],
    ];
    let key = PrivateKey::rsa_numbers(&numbers, Some("RSA")).unwrap();
    assert_eq!(key.name(), Some("RSA"));
    let expected = wrap(&rsa_algorithm(), &pkcs1(0, &numbers));
    assert_eq!(*key.pkcs8_der().expose(), *expected);
}

/// An `ECPrivateKey` of `parts` after its version.
fn ec_key(version: u8, parts: &[&[u8]]) -> Vec<u8> {
    let version = [0x02, 1, version];
    let mut all: Vec<&[u8]> = vec![&version];
    all.extend(parts);
    let algorithm = der::write_held(SEQUENCE, &[&oid(der::EC_PUBLIC_KEY), &oid(der::P256)]);
    wrap(&algorithm, &der::write_held(SEQUENCE, &all)).to_vec()
}

#[test]
fn an_ec_key_is_version_1_with_a_private_value_at_the_curve_s_length() {
    let private = der::write_held(OCTET_STRING, &[&[7; 32]]);
    let point = [[4].as_slice(), &[1; 64]].concat();
    let public = der::write_held(CONTEXT_1, &[&der::write_held(BIT_STRING, &[&[0], &point])]);
    let named = der::write_held(CONTEXT_0, &[&oid(der::P256)]);
    assert!(pkcs8(&ec_key(1, &[&private])).is_ok());
    assert!(pkcs8(&ec_key(1, &[&private, &named, &public])).is_ok());
    let short = der::write_held(OCTET_STRING, &[&[7; 31]]);
    let bad_point = der::write_held(
        CONTEXT_1,
        &[&der::write_held(BIT_STRING, &[&[0], &point[..64]])],
    );
    let not_bits = der::write_held(CONTEXT_1, &[&der::write_held(OCTET_STRING, &[&point])]);
    let unused = der::write_held(CONTEXT_1, &[&der::write_held(BIT_STRING, &[&[1], &point])]);
    let unknown = der::write_held(CONTEXT_0, &[&oid(&[0x2b, 0x81, 0x04, 0x00, 0x23])]);
    let not_oid = der::write_held(CONTEXT_0, &[&[0x05, 0]]);
    let cases: [(Vec<u8>, Reason); 9] = [
        (ec_key(0, &[&private]), Reason::Encoding),
        (ec_key(1, &[&short]), Reason::Invalid),
        (ec_key(1, &[&private, &bad_point]), Reason::Invalid),
        (ec_key(1, &[&private, &not_bits]), Reason::Encoding),
        (ec_key(1, &[&private, &unused]), Reason::Encoding),
        (ec_key(1, &[&private, &unknown]), Reason::Unsupported),
        (ec_key(1, &[&private, &not_oid]), Reason::Encoding),
        (ec_key(1, &[&private, &public, &named]), Reason::Encoding),
        (ec_key(1, &[]), Reason::Encoding),
    ];
    for (der, refused) in cases {
        assert_eq!(reason(pkcs8(&der)), refused, "{der:02x?}");
    }
    let not_sequence = wrap(
        &der::write_held(SEQUENCE, &[&oid(der::EC_PUBLIC_KEY), &oid(der::P256)]),
        &private,
    );
    assert_eq!(reason(pkcs8(&not_sequence)), Reason::Encoding);
}

#[test]
fn an_ec_and_an_ed25519_key_are_written_as_openssl_writes_them() {
    let ec = base64(EC_PKCS8);
    let private = ec[36..68].to_vec();
    let point = ec[ec.len() - 65..].to_vec();
    let key = PrivateKey::ec(Curve::P256, &private, &point, Some("EC")).unwrap();
    assert_eq!(*key.pkcs8_der().expose(), ec);
    assert_eq!(key.name(), Some("EC"));
    let ed = base64(ED_PKCS8);
    let key = PrivateKey::ed25519(&ed[ed.len() - 32..], None).unwrap();
    assert_eq!(*key.pkcs8_der().expose(), ed);
    assert_eq!(reason(PrivateKey::ed25519(&[7; 31], None)), Reason::Invalid);
}

#[test]
fn a_key_made_from_its_parts_is_the_one_openssl_writes_named_after_its_secret() {
    let ec = base64(EC_PKCS8);
    let (private, point) = (ec[36..68].to_vec(), ec[ec.len() - 65..].to_vec());
    let key =
        PrivateKey::from_ec(Curve::P256, &Secret::named("EC", private.clone()), &point).unwrap();
    assert_eq!(*key.pkcs8_der().expose(), ec);
    assert_eq!(
        (key.kind(), key.name()),
        (KeyKind::Ec(Curve::P256), Some("EC"))
    );
    let unnamed = PrivateKey::from_ec(Curve::P256, &Secret::new(private.clone()), &point);
    assert_eq!(unnamed.unwrap().name(), None);

    let ed = base64(ED_PKCS8);
    let seed = ed[ed.len() - 32..].to_vec();
    let key = PrivateKey::from_ed25519(&Secret::named("ED", seed)).unwrap();
    assert_eq!(*key.pkcs8_der().expose(), ed);
    assert_eq!((key.kind(), key.name()), (KeyKind::Ed25519, Some("ED")));
}

#[test]
fn a_key_is_not_made_from_parts_no_key_has_and_the_refusal_names_the_secret() {
    let ec = base64(EC_PKCS8);
    let (private, point) = (ec[36..68].to_vec(), ec[ec.len() - 65..].to_vec());
    let refused = |answer: Result<PrivateKey, KeyError>| {
        let error = answer.unwrap_err();
        (error.reason(), error.name().map(str::to_owned))
    };
    let named = |bytes: &[u8]| Secret::named("KEY", bytes.to_vec());
    let short = refused(PrivateKey::from_ec(
        Curve::P256,
        &named(&private[1..]),
        &point,
    ));
    assert_eq!(short, (Reason::Invalid, Some("KEY".to_owned())));
    // A point of the other curve's length is no point of this one.
    let other = refused(PrivateKey::from_ec(Curve::P384, &named(&private), &point));
    assert_eq!(other, (Reason::Invalid, Some("KEY".to_owned())));
    let mut compressed = point[..33].to_vec();
    compressed[0] = 0x02;
    let compressed = refused(PrivateKey::from_ec(
        Curve::P256,
        &named(&private),
        &compressed,
    ));
    assert_eq!(compressed, (Reason::Unsupported, Some("KEY".to_owned())));
    let seed = refused(PrivateKey::from_ed25519(&named(&[7; 33])));
    assert_eq!(seed, (Reason::Invalid, Some("KEY".to_owned())));
    let unnamed = PrivateKey::from_ed25519(&Secret::new(vec![7; 31])).unwrap_err();
    assert_eq!((unnamed.reason(), unnamed.name()), (Reason::Invalid, None));
}

#[test]
fn a_shared_key_is_a_secret_that_is_not_empty() {
    let key = SharedKey::from_text(&Secret::named("HOOK", "Jefe".to_owned())).unwrap();
    assert_eq!(*key.secret().expose(), b"Jefe");
    assert_eq!(key.name(), Some("HOOK"));
    let unnamed = SharedKey::new(Secret::new(vec![1])).unwrap();
    assert_eq!(unnamed.name(), None);
    let error = SharedKey::from_text(&Secret::named("EMPTY", String::new())).unwrap_err();
    assert_eq!(
        (error.reason(), error.name()),
        (Reason::Invalid, Some("EMPTY"))
    );
}

#[test]
fn a_signing_or_verifying_key_knows_its_kind_and_its_name_and_fits_its_algorithms() {
    let shared = SharedKey::from_text(&Secret::named("HOOK", "Jefe".to_owned())).unwrap();
    let private = PrivateKey::from_pem(&armoured_secret("ED", "PRIVATE KEY", ED_PKCS8)).unwrap();
    let public = PublicKey::ed25519(&[7; 32]).unwrap();
    let signing = [SigningKey::from(&shared), SigningKey::from(&private)];
    assert_eq!(
        signing.map(SigningKey::kind),
        [KeyKind::Shared, KeyKind::Ed25519]
    );
    assert_eq!(
        signing.map(|key| key.name().map(str::to_owned)),
        [Some("HOOK".to_owned()), Some("ED".to_owned())]
    );
    assert!(signing[0].fitting(Algorithm::HmacSha512).is_ok());
    assert_eq!(
        signing[1].fitting(Algorithm::RsaPkcs1Sha256).unwrap_err(),
        CryptoError::WrongKey {
            algorithm: Algorithm::RsaPkcs1Sha256,
            name: Some("ED".to_owned())
        }
    );
    let verifying = [VerifyingKey::from(&shared), VerifyingKey::from(&public)];
    assert_eq!(
        verifying.map(VerifyingKey::kind),
        [KeyKind::Shared, KeyKind::Ed25519]
    );
    assert_eq!(
        verifying.map(|key| key.name().map(str::to_owned)),
        [Some("HOOK".to_owned()), None]
    );
    assert!(verifying[1].fitting(Algorithm::Ed25519).is_ok());
    assert_eq!(
        verifying[0].fitting(Algorithm::Ed25519).unwrap_err(),
        CryptoError::WrongKey {
            algorithm: Algorithm::Ed25519,
            name: Some("HOOK".to_owned())
        }
    );
    assert_eq!(
        verifying[1].fitting(Algorithm::HmacSha256).unwrap_err(),
        CryptoError::WrongKey {
            algorithm: Algorithm::HmacSha256,
            name: None
        }
    );
}

#[test]
fn the_largest_key_read_as_der_is_read_again_from_its_pem() {
    let modulus = vec![0xff; MOST_RSA_BYTES];
    let large = vec![0x7f; MOST_KEY_BYTES - MOST_RSA_BYTES - 100];
    let numbers: [&[u8]; 8] = [&modulus, &[3], &large, &[7], &[11], &[13], &[17], &[19]];
    let key = PrivateKey::rsa_numbers(&numbers, Some("LARGE")).unwrap();
    let pem = key.to_pem();
    assert!(pem.expose().len() > MOST_KEY_BYTES);
    let again = PrivateKey::from_pem(&pem).unwrap();
    assert_eq!(again.pkcs8_der().expose(), key.pkcs8_der().expose());
    let padded = format!(
        "{}{}",
        pem.expose(),
        " ".repeat(MOST_TEXT_BYTES - pem.expose().len())
    );
    assert!(PrivateKey::from_pem(&Secret::new(padded)).is_ok());
}

/// A SEC1 `ECPrivateKey` of `parts` after its version, outside PKCS#8.
fn sec1_key(version: u8, parts: &[&[u8]]) -> Vec<u8> {
    let version = [0x02, 1, version];
    let mut all: Vec<&[u8]> = vec![&version];
    all.extend(parts);
    der::write_held(SEQUENCE, &all).to_vec()
}

fn sec1(der: &[u8]) -> Result<PrivateKey, KeyError> {
    PrivateKey::from_sec1(&Secret::new(der.to_vec()))
}

#[test]
fn a_sec1_key_is_written_into_pkcs8_on_the_curve_it_names() {
    let der = base64(EC_SEC1);
    let algorithm = der::write_held(SEQUENCE, &[&oid(der::EC_PUBLIC_KEY), &oid(der::P256)]);
    let expected = wrap(&algorithm, &der);
    let key = PrivateKey::from_pem(&armoured_secret("EC", "EC PRIVATE KEY", EC_SEC1)).unwrap();
    assert_eq!(key.kind(), KeyKind::Ec(Curve::P256));
    assert_eq!(key.name(), Some("EC"));
    assert_eq!(*key.pkcs8_der().expose(), *expected);
    let held = key.pkcs8_der().expose();
    assert_eq!(held.capacity(), held.len(), "written once, at its size");
    let from_der = PrivateKey::from_sec1(&Secret::named("DER", der)).unwrap();
    assert_eq!(*from_der.pkcs8_der().expose(), *expected);
    assert_eq!(from_der.name(), Some("DER"));
    // What it is written into is read again as PKCS#8, and is the same key.
    let again = PrivateKey::from_pem(&key.to_pem()).unwrap();
    assert_eq!(again.pkcs8_der().expose(), key.pkcs8_der().expose());
    assert_eq!(again.kind(), KeyKind::Ec(Curve::P256));
}

#[test]
fn a_sec1_key_on_p384_is_read_with_or_without_its_public_key() {
    let private = der::write_held(OCTET_STRING, &[&[7; 48]]);
    let named = der::write_held(CONTEXT_0, &[&oid(der::P384)]);
    let point = [[4].as_slice(), &[1; 96]].concat();
    let public = der::write_held(CONTEXT_1, &[&der::write_held(BIT_STRING, &[&[0], &point])]);
    for parts in [
        vec![&private[..], &named[..]],
        vec![&private[..], &named[..], &public[..]],
    ] {
        let der = sec1_key(1, &parts);
        let key = sec1(&der).unwrap();
        assert_eq!(key.kind(), KeyKind::Ec(Curve::P384));
        assert_eq!(key.name(), None);
        let algorithm = der::write_held(SEQUENCE, &[&oid(der::EC_PUBLIC_KEY), &oid(der::P384)]);
        assert_eq!(*key.pkcs8_der().expose(), *wrap(&algorithm, &der));
    }
}

#[test]
fn a_sec1_key_that_cannot_be_placed_on_a_curve_is_refused() {
    let private = der::write_held(OCTET_STRING, &[&[7; 32]]);
    let long = der::write_held(OCTET_STRING, &[&[7; 48]]);
    let named = der::write_held(CONTEXT_0, &[&oid(der::P256)]);
    let point = [[4].as_slice(), &[1; 64]].concat();
    let public = der::write_held(CONTEXT_1, &[&der::write_held(BIT_STRING, &[&[0], &point])]);
    let unknown = der::write_held(CONTEXT_0, &[&oid(&[0x2b, 0x81, 0x04, 0x00, 0x23])]);
    let not_oid = der::write_held(CONTEXT_0, &[&[0x05, 0]]);
    let two = der::write_held(CONTEXT_0, &[&oid(der::P256), &oid(der::P256)]);
    let cases: [(Vec<u8>, Reason); 12] = [
        // No curve is named, alone and before a public key.
        (sec1_key(1, &[&private]), Reason::Encoding),
        (sec1_key(1, &[&private, &public]), Reason::Encoding),
        (sec1_key(1, &[&private, &unknown]), Reason::Unsupported),
        (sec1_key(1, &[&private, &not_oid]), Reason::Encoding),
        (sec1_key(1, &[&private, &two]), Reason::Encoding),
        // The curve is named, and the key is not one on it.
        (sec1_key(1, &[&long, &named]), Reason::Invalid),
        (sec1_key(0, &[&private, &named]), Reason::Encoding),
        (sec1_key(1, &[&private, &named, &named]), Reason::Encoding),
        (sec1_key(1, &[&named]), Reason::Encoding),
        (sec1_key(1, &[]), Reason::Encoding),
        (private.to_vec(), Reason::Encoding),
        (Vec::new(), Reason::Encoding),
    ];
    for (der, refused) in cases {
        assert_eq!(reason(sec1(&der)), refused, "{der:02x?}");
    }
    let version = [0x02, 2, 0x01, 0x00];
    let wide = der::write_held(SEQUENCE, &[&version, &private, &named]);
    assert_eq!(reason(sec1(&wide)), Reason::Encoding);
    let after = [&sec1_key(1, &[&private, &named])[..], &[0]].concat();
    assert_eq!(reason(sec1(&after)), Reason::Encoding);
}

#[test]
fn a_sec1_key_that_cannot_be_read_names_its_secret_and_is_bounded() {
    let error = PrivateKey::from_sec1(&Secret::named("KEY", vec![0x30, 0])).unwrap_err();
    assert_eq!(
        (error.reason(), error.name()),
        (Reason::Encoding, Some("KEY"))
    );
    let error = PrivateKey::from_pem(&Secret::named("KEY", armoured("EC PRIVATE KEY", "AAEC")))
        .unwrap_err();
    assert_eq!(
        (error.reason(), error.name()),
        (Reason::Encoding, Some("KEY"))
    );
    // A structure that names its curve and then runs past what a key is
    // read from.
    let private = der::write_held(OCTET_STRING, &[&[7; 32]]);
    let named = der::write_held(CONTEXT_0, &[&oid(der::P256)]);
    let filler = der::write_held(CONTEXT_1, &[&vec![0; MOST_KEY_BYTES]]);
    let huge = sec1_key(1, &[&private, &named, &filler]);
    assert_eq!(reason(sec1(&huge)), Reason::TooLarge);
}

#[test]
fn a_key_carries_the_public_key_written_beside_its_private_value_and_only_that() {
    let read = |body: &str| PrivateKey::from_pem(&armoured_secret("K", "PRIVATE KEY", body));
    let public = |pem: &str| Some(PublicKey::from_pem(pem).unwrap());
    assert_eq!(read(RSA_PKCS8).unwrap().carried(), public(RSA_SPKI));
    assert_eq!(read(EC_PKCS8).unwrap().carried(), public(EC_SPKI));
    assert_eq!(
        read(RFC8410_PRIVATE_V2).unwrap().carried(),
        public(RFC8410_PUBLIC)
    );
    assert_eq!(read(ED_PKCS8).unwrap().carried(), None);
    assert_eq!(read(RFC8410_PRIVATE).unwrap().carried(), None);

    let private = der::write_held(OCTET_STRING, &[&[7; 32]]);
    assert_eq!(pkcs8(&ec_key(1, &[&private])).unwrap().carried(), None);

    let (algorithm, seed) = ed25519();
    let point = PublicKey::from_pem(ED_SPKI).unwrap();
    let Material::Ed25519(bytes) = point.material() else {
        panic!("{point:?}")
    };
    let bits = der::write_held(BIT_STRING, &[&[0], bytes.as_slice()]);
    let mut implicit = bits.to_vec();
    implicit[0] = 0x81;
    let wrapped = der::write_held(CONTEXT_1, &[&bits]);
    let attributes = der::write_held(CONTEXT_0, &[&der::write_held(SEQUENCE, &[])]);
    for rest in [
        vec![implicit.as_slice()],
        vec![wrapped.as_slice()],
        vec![attributes.as_slice(), implicit.as_slice()],
        vec![attributes.as_slice(), wrapped.as_slice()],
    ] {
        let key = pkcs8(&info(1, &algorithm, &seed, &rest)).unwrap();
        assert_eq!(key.carried(), Some(point.clone()), "{rest:02x?}");
    }
    let key = pkcs8(&info(1, &algorithm, &seed, &[&attributes])).unwrap();
    assert_eq!(key.carried(), None);
}
