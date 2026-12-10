use super::*;
use crate::testing::{RFC8037, base64url, json};

/// A value of a key's member.
#[derive(Clone)]
enum V {
    Int(i64),
    Bytes(Vec<u8>),
    Text(&'static str),
    Bool(bool),
    Array(Vec<V>),
}

/// The head of a CBOR item of major type `major` and argument `argument`.
fn head(major: u8, argument: u64) -> Vec<u8> {
    let major = major << 5;
    match argument {
        0..=23 => vec![major | u8::try_from(argument).unwrap()],
        24..=0xff => vec![major | 0x18, u8::try_from(argument).unwrap()],
        0x100..=0xffff => [
            &[major | 0x19][..],
            &u16::try_from(argument).unwrap().to_be_bytes(),
        ]
        .concat(),
        _ => [
            &[major | 0x1a][..],
            &u32::try_from(argument).unwrap().to_be_bytes(),
        ]
        .concat(),
    }
}

fn encoded(value: &V) -> Vec<u8> {
    match value {
        V::Int(number) if *number >= 0 => head(0, number.unsigned_abs()),
        // The argument of a negative integer `n` is `-1 - n`, its complement.
        V::Int(number) => head(1, u64::try_from(!number).unwrap()),
        V::Bytes(bytes) => [head(2, bytes.len() as u64), bytes.clone()].concat(),
        V::Text(text) => [head(3, text.len() as u64), text.as_bytes().to_vec()].concat(),
        V::Bool(false) => vec![0xf4],
        V::Bool(true) => vec![0xf5],
        V::Array(items) => {
            let mut out = head(4, items.len() as u64);
            for item in items {
                out.extend(encoded(item));
            }
            out
        }
    }
}

/// The map of `members` in CTAP2's canonical form: its keys in the order
/// of their bytes.
fn cose(members: &[(i64, V)]) -> Vec<u8> {
    let mut entries: Vec<(Vec<u8>, Vec<u8>)> = members
        .iter()
        .map(|(label, value)| (encoded(&V::Int(*label)), encoded(value)))
        .collect();
    entries.sort();
    let mut out = head(5, entries.len() as u64);
    for (label, value) in entries {
        out.extend(label);
        out.extend(value);
    }
    out
}

fn hex(text: &str) -> Vec<u8> {
    (0..text.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(&text[at..at.saturating_add(2)], 16).unwrap())
        .collect()
}

/// RFC 9052's key of `meriadoc.brandybuck@buckland.example`, on P-256
/// (appendix C.7.1).
fn meriadoc() -> Vec<(i64, V)> {
    vec![
        (1, V::Int(2)),
        (3, V::Int(-7)),
        (-1, V::Int(1)),
        (
            -2,
            V::Bytes(hex(
                "65eda5a12577c2bae829437fe338701a10aaa375e1bb5b5de108de439c08551d",
            )),
        ),
        (
            -3,
            V::Bytes(hex(
                "1e52ed75701163f7f9e40ddf9f341b3dc9ba860af7e0ca7ca7e9eecd0084d19c",
            )),
        ),
    ]
}

fn with(mut members: Vec<(i64, V)>, label: i64, value: V) -> Vec<(i64, V)> {
    members.retain(|(found, _)| *found != label);
    members.push((label, value));
    members
}

fn without(mut members: Vec<(i64, V)>, label: i64) -> Vec<(i64, V)> {
    members.retain(|(found, _)| *found != label);
    members
}

fn reason(bytes: &[u8]) -> Reason {
    PublicKey::from_cose(bytes).unwrap_err().reason()
}

#[test]
fn an_ec2_key_on_p_256_is_read_with_its_algorithm_and_its_length() {
    let bytes = cose(&meriadoc());
    let read = PublicKey::from_cose(&bytes).unwrap();
    assert_eq!(read.algorithm(), Algorithm::EcdsaP256Sha256);
    assert_eq!(read.length(), bytes.len());
    assert_eq!(read.key().kind(), KeyKind::Ec(Curve::P256));
    let point = [
        vec![4],
        hex("65eda5a12577c2bae829437fe338701a10aaa375e1bb5b5de108de439c08551d"),
        hex("1e52ed75701163f7f9e40ddf9f341b3dc9ba860af7e0ca7ca7e9eecd0084d19c"),
    ]
    .concat();
    assert_eq!(read.into_key(), PublicKey::ec(Curve::P256, &point).unwrap());
}

#[test]
fn what_follows_the_key_is_left_for_the_caller() {
    let key = cose(&meriadoc());
    let followed = [key.clone(), vec![0xa1, 0x01, 0x02]].concat();
    let read = PublicKey::from_cose(&followed).unwrap();
    assert_eq!(read.length(), key.len());
}

#[test]
fn an_ec2_key_on_p_384_and_an_okp_key_on_ed25519_are_read() {
    let p384 = cose(&[
        (1, V::Int(2)),
        (3, V::Int(-35)),
        (-1, V::Int(2)),
        (-2, V::Bytes(vec![1; 48])),
        (-3, V::Bytes(vec![2; 48])),
    ]);
    let read = PublicKey::from_cose(&p384).unwrap();
    assert_eq!(
        (read.algorithm(), read.key().kind()),
        (Algorithm::EcdsaP384Sha384, KeyKind::Ec(Curve::P384))
    );
    let x = base64url(json(RFC8037)["jwk"]["x"].as_str().unwrap());
    for alg in [-8, -19] {
        let ed = cose(&[
            (1, V::Int(1)),
            (3, V::Int(alg)),
            (-1, V::Int(6)),
            (-2, V::Bytes(x.clone())),
        ]);
        let read = PublicKey::from_cose(&ed).unwrap();
        assert_eq!(read.algorithm(), Algorithm::Ed25519);
        assert_eq!(read.into_key(), PublicKey::ed25519(&x).unwrap());
    }
}

#[test]
fn an_rsa_key_is_read_under_each_of_its_algorithms() {
    let modulus = [vec![0xc5], vec![0x11; 255]].concat();
    for (alg, algorithm) in [
        (-257, Algorithm::RsaPkcs1Sha256),
        (-37, Algorithm::RsaPssSha256),
        (-65535, Algorithm::RsaPkcs1Sha1),
    ] {
        let bytes = cose(&[
            (1, V::Int(3)),
            (3, V::Int(alg)),
            (-1, V::Bytes(modulus.clone())),
            (-2, V::Bytes(vec![1, 0, 1])),
        ]);
        let read = PublicKey::from_cose(&bytes).unwrap();
        assert_eq!(read.algorithm(), algorithm);
        assert_eq!(
            read.into_key(),
            PublicKey::rsa(&modulus, &[1, 0, 1]).unwrap()
        );
    }
}

#[test]
fn an_akp_key_is_read_as_ml_dsa_of_the_parameter_set_its_algorithm_names() {
    for (alg, kind, length) in [
        (-48, KeyKind::MlDsa44, 1312),
        (-49, KeyKind::MlDsa65, 1952),
        (-50, KeyKind::MlDsa87, 2592),
    ] {
        let bytes = cose(&[
            (1, V::Int(7)),
            (3, V::Int(alg)),
            (-1, V::Bytes(vec![3; length])),
        ]);
        let read = PublicKey::from_cose(&bytes).unwrap();
        assert_eq!(read.key().kind(), kind);
        assert_eq!(read.length(), bytes.len());
        let wrong = cose(&[
            (1, V::Int(7)),
            (3, V::Int(alg)),
            (-1, V::Bytes(vec![3; 1000])),
        ]);
        assert_eq!(reason(&wrong), Reason::Invalid);
    }
    let not_ml_dsa = cose(&[
        (1, V::Int(7)),
        (3, V::Int(-7)),
        (-1, V::Bytes(vec![3; 1312])),
    ]);
    assert_eq!(reason(&not_ml_dsa), Reason::Invalid);
    let private = cose(&[
        (1, V::Int(7)),
        (3, V::Int(-48)),
        (-1, V::Bytes(vec![3; 1312])),
        (-2, V::Bytes(vec![4; 32])),
    ]);
    assert_eq!(reason(&private), Reason::Invalid);
}

#[test]
fn the_algorithm_is_required_and_fits_the_key() {
    assert_eq!(reason(&cose(&without(meriadoc(), 3))), Reason::Encoding);
    assert_eq!(
        reason(&cose(&with(meriadoc(), 3, V::Int(-35)))),
        Reason::Invalid
    );
    assert_eq!(
        reason(&cose(&with(meriadoc(), 3, V::Int(-8)))),
        Reason::Invalid
    );
    assert_eq!(
        reason(&cose(&with(meriadoc(), 3, V::Int(-257)))),
        Reason::Invalid
    );
    assert_eq!(
        reason(&cose(&with(meriadoc(), 3, V::Int(-36)))),
        Reason::Unsupported
    );
    assert_eq!(
        reason(&cose(&with(meriadoc(), 3, V::Text("ES256")))),
        Reason::Unsupported
    );
    assert_eq!(
        reason(&cose(&with(meriadoc(), 3, V::Bytes(vec![7])))),
        Reason::Encoding
    );
    let read = PublicKey::from_cose(&cose(&with(meriadoc(), 3, V::Int(-9)))).unwrap();
    assert_eq!(read.algorithm(), Algorithm::EcdsaP256Sha256);
}

#[test]
fn each_coordinate_is_as_long_as_its_curve_s_and_none_is_compressed() {
    assert_eq!(
        reason(&cose(&with(meriadoc(), -2, V::Bytes(vec![1; 31])))),
        Reason::Invalid
    );
    assert_eq!(
        reason(&cose(&with(meriadoc(), -3, V::Bytes(vec![1; 33])))),
        Reason::Invalid
    );
    // Together as long as a point, each of another length than the curve's.
    let shifted = with(meriadoc(), -2, V::Bytes(vec![1; 31]));
    assert_eq!(
        reason(&cose(&with(shifted, -3, V::Bytes(vec![1; 33])))),
        Reason::Invalid
    );
    assert_eq!(
        reason(&cose(&with(
            meriadoc(),
            -2,
            V::Bytes([vec![0], vec![1; 32]].concat())
        ))),
        Reason::Invalid
    );
    assert_eq!(
        reason(&cose(&with(meriadoc(), -3, V::Bool(true)))),
        Reason::Unsupported
    );
    assert_eq!(
        reason(&cose(&with(meriadoc(), -3, V::Bool(false)))),
        Reason::Unsupported
    );
    assert_eq!(reason(&cose(&without(meriadoc(), -3))), Reason::Encoding);
    assert_eq!(reason(&cose(&without(meriadoc(), -2))), Reason::Encoding);
    assert_eq!(
        reason(&cose(&with(meriadoc(), -2, V::Int(1)))),
        Reason::Encoding
    );
    assert_eq!(
        reason(&cose(&with(meriadoc(), -3, V::Int(1)))),
        Reason::Encoding
    );
}

#[test]
fn a_type_or_a_curve_not_read_here_is_unsupported() {
    assert_eq!(
        reason(&cose(&with(meriadoc(), -1, V::Int(3)))),
        Reason::Unsupported
    );
    assert_eq!(
        reason(&cose(&with(meriadoc(), -1, V::Text("P-256")))),
        Reason::Unsupported
    );
    assert_eq!(
        reason(&cose(&with(meriadoc(), 1, V::Int(4)))),
        Reason::Unsupported
    );
    assert_eq!(
        reason(&cose(&with(meriadoc(), 1, V::Text("EC2")))),
        Reason::Unsupported
    );
    assert_eq!(reason(&cose(&without(meriadoc(), 1))), Reason::Encoding);
    assert_eq!(reason(&cose(&without(meriadoc(), -1))), Reason::Encoding);
    let x448 = cose(&[
        (1, V::Int(1)),
        (3, V::Int(-8)),
        (-1, V::Int(4)),
        (-2, V::Bytes(vec![9; 32])),
    ]);
    assert_eq!(reason(&x448), Reason::Unsupported);
    let ed_short = cose(&[
        (1, V::Int(1)),
        (3, V::Int(-8)),
        (-1, V::Int(6)),
        (-2, V::Bytes(vec![9; 31])),
    ]);
    assert_eq!(reason(&ed_short), Reason::Invalid);
}

#[test]
fn a_key_that_carries_a_private_part_is_refused() {
    assert_eq!(
        reason(&cose(&with(meriadoc(), -4, V::Bytes(vec![1; 32])))),
        Reason::Invalid
    );
    let ed = cose(&[
        (1, V::Int(1)),
        (3, V::Int(-8)),
        (-1, V::Int(6)),
        (-2, V::Bytes(vec![9; 32])),
        (-4, V::Bytes(vec![9; 32])),
    ]);
    assert_eq!(reason(&ed), Reason::Invalid);
    for label in -12..=-3 {
        let rsa = cose(&[
            (1, V::Int(3)),
            (3, V::Int(-257)),
            (-1, V::Bytes(vec![0xc5; 256])),
            (-2, V::Bytes(vec![1, 0, 1])),
            (label, V::Bytes(vec![1])),
        ]);
        assert_eq!(reason(&rsa), Reason::Invalid, "{label}");
    }
}

#[test]
fn a_member_not_read_here_is_passed_over() {
    let read = PublicKey::from_cose(&cose(&with(meriadoc(), 2, V::Bytes(b"11".to_vec()))));
    assert_eq!(read.unwrap().algorithm(), Algorithm::EcdsaP256Sha256);
    let read = PublicKey::from_cose(&cose(&with(meriadoc(), -70000, V::Text("more"))));
    assert_eq!(read.unwrap().algorithm(), Algorithm::EcdsaP256Sha256);
    // `key_ops`, an array, one level down.
    let with_ops = cose(&with(meriadoc(), 4, V::Array(vec![V::Int(2)])));
    assert_eq!(
        PublicKey::from_cose(&with_ops).unwrap().algorithm(),
        Algorithm::EcdsaP256Sha256
    );
}

#[test]
fn bytes_that_are_no_canonical_map_are_refused() {
    let key = cose(&meriadoc());
    assert_eq!(reason(&[]), Reason::Encoding);
    assert_eq!(reason(&key[..key.len() - 1]), Reason::Encoding);
    assert_eq!(reason(&[0x81, 0x01]), Reason::Encoding);
    assert_eq!(reason(&[0x18, 0x01]), Reason::Encoding, "not minimal");
    // The same members, unsorted.
    let mut unsorted = vec![0xa2, 0x03, 0x26, 0x01, 0x02];
    assert_eq!(reason(&unsorted), Reason::Encoding);
    unsorted[1] = 0x01;
    assert_eq!(reason(&unsorted), Reason::Encoding, "a key written twice");
    // A key with a member nested three deep.
    let deep = [vec![0xa1, 0x04, 0x81, 0x81, 0x01]].concat();
    assert_eq!(reason(&deep), Reason::TooLarge);
    let many: Vec<(i64, V)> = (10..50).map(|label| (label, V::Int(0))).collect();
    assert_eq!(reason(&cose(&many)), Reason::TooLarge);
    assert_eq!(reason(&vec![0x40; 70 * 1024]), Reason::TooLarge);
}

#[test]
fn a_key_with_an_alg_past_an_i64_names_none() {
    let mut members = meriadoc();
    members.retain(|(label, _)| *label != 3);
    let key = cose(&members);
    // The same map with `alg` as the most negative integer CBOR writes.
    let count = key[0] & 0x1f;
    let alg = [vec![0x03, 0x3b], vec![0xff; 8]].concat();
    let rest = key[1..].to_vec();
    // `kty` is first, then `alg`.
    let first = rest[..2].to_vec();
    let written = [
        vec![0xa0 | count.saturating_add(1)],
        first,
        alg,
        rest[2..].to_vec(),
    ]
    .concat();
    assert_eq!(reason(&written), Reason::Unsupported);
}
