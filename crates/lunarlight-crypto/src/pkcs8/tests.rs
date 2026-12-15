use lunarlight_secret::Secret;

use super::*;
use crate::algorithm::{Curve, KeyKind};
use crate::private::PrivateKey;
use crate::public::{Material, PublicKey};
use crate::testing::{ED_PKCS8, RFC8410_PRIVATE, RFC8410_PRIVATE_V2, RFC8410_PUBLIC, base64};

/// RFC 8032's first seed, which RFC 8037's key and RFC 8410's are not.
const SEED: [u8; 32] = [7; 32];

/// The Ed25519 `AlgorithmIdentifier`.
fn algorithm() -> Vec<u8> {
    der::write(Tag::SEQUENCE, &[&der::write(Tag::OID, &[der::ED25519])])
}

/// The octet string of a key that holds the octet string of `seed`.
fn key(seed: &[u8]) -> Vec<u8> {
    der::write(
        Tag::OCTET_STRING,
        &[&der::write(Tag::OCTET_STRING, &[seed])],
    )
}

/// A `OneAsymmetricKey` of `version`, its algorithm, its key, and `rest`.
fn info(version: &[u8], algorithm: &[u8], key: &[u8], rest: &[&[u8]]) -> Vec<u8> {
    let integer = der::write(Tag::INTEGER, &[version]);
    let mut parts: Vec<&[u8]> = vec![&integer, algorithm, key];
    parts.extend(rest);
    der::write(Tag::SEQUENCE, &parts)
}

/// The public key `bits` holds, written as RFC 5958 tags it, `[1]` in
/// place of a `BIT STRING`.
fn implicit(bits: &[u8]) -> Vec<u8> {
    der::write(Tag::implicit(1), &[&[0], bits])
}

/// The public key `bits` holds, written as some writers write it: a
/// `BIT STRING` wrapped in `[1]`.
fn wrapped(bits: &[u8]) -> Vec<u8> {
    der::write(
        Tag::explicit(1),
        &[&der::write(Tag::BIT_STRING, &[&[0], bits])],
    )
}

fn reason(der: &[u8]) -> Reason {
    Ed25519Pkcs8::read(der).unwrap_err().reason()
}

#[test]
fn the_prefix_and_a_seed_are_the_key_the_crate_writes_for_the_seed() {
    let written = PrivateKey::from_ed25519(&Secret::new(SEED.to_vec())).unwrap();
    let joined = [ED25519_PKCS8_PREFIX.as_slice(), &SEED].concat();
    assert_eq!(*written.pkcs8_der().expose(), joined);
    let read = Ed25519Pkcs8::read(&joined).unwrap();
    assert_eq!((read.seed(), read.public()), (&SEED, None));
}

#[test]
fn the_unpaired_prefix_and_a_scalar_are_a_key_on_p256_without_its_point() {
    let joined = [P256_UNPAIRED_PKCS8_PREFIX.as_slice(), &[1; 32]].concat();
    let key = PrivateKey::from_pkcs8(Secret::new(joined)).unwrap();
    assert_eq!(key.kind(), KeyKind::Ec(Curve::P256));
    assert_eq!(key.ec_point(), None);
}

#[test]
fn every_way_a_key_is_written_is_read_to_its_seed_and_the_public_key_it_carries() {
    let public = PublicKey::from_pem(RFC8410_PUBLIC).unwrap();
    let Material::Ed25519(point) = public.material() else {
        panic!("{public:?}")
    };
    let v2 = base64(RFC8410_PRIVATE_V2);
    let read = Ed25519Pkcs8::read(&v2).unwrap();
    assert_eq!(read.public(), Some(point));
    let v1 = base64(RFC8410_PRIVATE);
    let alone = Ed25519Pkcs8::read(&v1).unwrap();
    assert_eq!((alone.seed(), alone.public()), (read.seed(), None));
    let openssl = base64(ED_PKCS8);
    assert_eq!(&openssl[..16], ED25519_PKCS8_PREFIX);
    assert_eq!(Ed25519Pkcs8::read(&openssl).unwrap().seed(), &openssl[16..]);

    let (algorithm, key) = (algorithm(), key(&SEED));
    let attributes = der::write(Tag::explicit(0), &[&der::write(Tag::SEQUENCE, &[])]);
    for rest in [
        vec![implicit(&[9; 32])],
        vec![wrapped(&[9; 32])],
        vec![attributes.clone(), implicit(&[9; 32])],
        vec![attributes.clone(), wrapped(&[9; 32])],
    ] {
        let rest: Vec<&[u8]> = rest.iter().map(Vec::as_slice).collect();
        let der = info(&[1], &algorithm, &key, &rest);
        let read = Ed25519Pkcs8::read(&der).unwrap();
        assert_eq!((read.seed(), read.public()), (&SEED, Some(&[9; 32])));
    }
    for version in [0, 1] {
        let der = info(&[version], &algorithm, &key, &[&attributes]);
        let read = Ed25519Pkcs8::read(&der).unwrap();
        assert_eq!(read.public(), None, "{version}");
    }
}

#[test]
fn a_key_of_another_algorithm_is_unsupported() {
    let ec = der::write(
        Tag::SEQUENCE,
        &[
            &der::write(Tag::OID, &[&[0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01]]),
            &der::write(
                Tag::OID,
                &[&[0x2a, 0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07]],
            ),
        ],
    );
    assert_eq!(
        reason(&info(&[0], &ec, &key(&SEED), &[])),
        Reason::Unsupported
    );
    let x25519 = der::write(
        Tag::SEQUENCE,
        &[&der::write(Tag::OID, &[&[0x2b, 0x65, 0x6e]])],
    );
    assert_eq!(
        reason(&info(&[0], &x25519, &key(&SEED), &[])),
        Reason::Unsupported
    );
}

#[test]
fn a_seed_of_another_length_is_invalid() {
    for length in [0, 31, 33, 64] {
        let der = info(&[0], &algorithm(), &key(&vec![7; length]), &[]);
        assert_eq!(reason(&der), Reason::Invalid, "{length}");
    }
}

#[test]
fn a_key_longer_than_the_most_bytes_is_refused_before_it_is_read() {
    let padded = |filler: usize| {
        let attributes = der::write(Tag::explicit(0), &[&vec![0; filler]]);
        info(&[0], &algorithm(), &key(&SEED), &[&attributes])
    };
    let around = padded(MOST_KEY_BYTES).len() - MOST_KEY_BYTES;
    let most = padded(MOST_KEY_BYTES - around);
    assert_eq!(most.len(), MOST_KEY_BYTES);
    assert_eq!(Ed25519Pkcs8::read(&most).unwrap().seed(), &SEED);
    assert_eq!(
        reason(&padded(MOST_KEY_BYTES - around + 1)),
        Reason::TooLarge
    );
}

#[test]
fn every_structure_that_is_not_the_one_written_is_refused_as_its_encoding() {
    let (algorithm, key) = (algorithm(), key(&SEED));
    let whole = info(&[0], &algorithm, &key, &[]);
    let with_parameters = der::write(
        Tag::SEQUENCE,
        &[&der::write(Tag::OID, &[der::ED25519]), &[0x05, 0x00]],
    );
    let bare_seed = der::write(Tag::OCTET_STRING, &[&SEED]);
    let trailing_seed = der::write(
        Tag::OCTET_STRING,
        &[&der::write(Tag::OCTET_STRING, &[&SEED]), &[0]],
    );
    let as_sequence = der::write(Tag::SEQUENCE, &[&whole[2..]]);
    let unused_bits = der::write(Tag::implicit(1), &[&[1], &[9; 32]]);
    let short_public = implicit(&[9; 31]);
    let long_public = wrapped(&[9; 33]);
    let wrapped_other = der::write(
        Tag::explicit(1),
        &[&der::write(Tag::OCTET_STRING, &[&[9; 32]])],
    );
    let malformed: [(&str, Vec<u8>); 17] = [
        ("empty", vec![]),
        ("not a sequence", der::write(Tag::SET, &[&whole[2..]])),
        ("cut short", whole[..whole.len() - 1].to_vec()),
        ("something after", [whole.as_slice(), &[0]].concat()),
        ("no version", der::write(Tag::SEQUENCE, &[&algorithm, &key])),
        ("version 2", info(&[2], &algorithm, &key, &[])),
        ("version not minimal", info(&[0, 1], &algorithm, &key, &[])),
        (
            "no algorithm",
            der::write(Tag::SEQUENCE, &[&[0x02, 1, 0], &key]),
        ),
        ("parameters", info(&[0], &with_parameters, &key, &[])),
        (
            "no oid",
            info(&[0], &der::write(Tag::SEQUENCE, &[]), &key, &[]),
        ),
        (
            "seed bare",
            info(
                &[0],
                &algorithm,
                &der::write(Tag::OCTET_STRING, &[&bare_seed[2..]]),
                &[],
            ),
        ),
        (
            "seed with something after",
            info(&[0], &algorithm, &trailing_seed, &[]),
        ),
        (
            "key in a sequence",
            info(&[0], &algorithm, &as_sequence, &[]),
        ),
        (
            "version 0 carrying a key",
            info(&[0], &algorithm, &key, &[&implicit(&[9; 32])]),
        ),
        ("unused bits", info(&[1], &algorithm, &key, &[&unused_bits])),
        (
            "public key too short",
            info(&[1], &algorithm, &key, &[&short_public]),
        ),
        (
            "public key too long",
            info(&[1], &algorithm, &key, &[&long_public]),
        ),
    ];
    for (named, der) in malformed {
        assert_eq!(reason(&der), Reason::Encoding, "{named}");
    }
    for rest in [
        wrapped_other,
        der::write(Tag::BIT_STRING, &[&[0], &[9; 32]]),
    ] {
        let der = info(&[1], &algorithm, &key, &[&rest]);
        assert_eq!(reason(&der), Reason::Encoding, "{rest:02x?}");
    }
    let twice = info(
        &[1],
        &algorithm,
        &key,
        &[&implicit(&[9; 32]), &implicit(&[9; 32])],
    );
    assert_eq!(reason(&twice), Reason::Encoding);
}

#[test]
fn the_seed_is_never_shown() {
    let der = base64(RFC8410_PRIVATE_V2);
    let read = Ed25519Pkcs8::read(&der).unwrap();
    let shown = format!("{read:?}");
    assert!(shown.contains(REDACTED), "{shown}");
    let seed = format!("{:?}", read.seed());
    assert!(!shown.contains(&seed[1..seed.len() - 1]), "{shown}");
}
