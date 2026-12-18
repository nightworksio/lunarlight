use super::*;
use crate::testing::{
    EC_SPKI, ED_SPKI, RFC7515_A2, RFC7515_A3, RFC7517_A1, RFC8037, RFC8410_PUBLIC,
    RSA_PKCS1_PUBLIC, RSA_SPKI, armoured, base64url, der_of, json,
};

/// The public RSA key of RFC 7515 A.2, from its JWK's numbers.
fn rsa_key() -> PublicKey {
    let jwk = &json(RFC7515_A2)["jwk"];
    PublicKey::rsa(
        &base64url(jwk["n"].as_str().unwrap()),
        &base64url(jwk["e"].as_str().unwrap()),
    )
    .unwrap()
}

/// The public EC key of RFC 7515 A.3, from its JWK's coordinates.
fn ec_key() -> PublicKey {
    let jwk = &json(RFC7515_A3)["jwk"];
    let point = [
        vec![0x04],
        base64url(jwk["x"].as_str().unwrap()),
        base64url(jwk["y"].as_str().unwrap()),
    ]
    .concat();
    PublicKey::ec(Curve::P256, &point).unwrap()
}

/// The Ed25519 key of RFC 8037.
fn ed_key() -> PublicKey {
    PublicKey::ed25519(&base64url(json(RFC8037)["jwk"]["x"].as_str().unwrap())).unwrap()
}

fn reason<T: fmt::Debug>(answer: Result<T, KeyError>) -> Reason {
    answer.unwrap_err().reason()
}

#[test]
fn a_subject_public_key_info_openssl_wrote_reads_as_the_jwk_s_key() {
    assert_eq!(PublicKey::from_pem(RSA_SPKI).unwrap(), rsa_key());
    assert_eq!(PublicKey::from_pem(EC_SPKI).unwrap(), ec_key());
    assert_eq!(PublicKey::from_pem(ED_SPKI).unwrap(), ed_key());
    assert_eq!(PublicKey::from_spki(&der_of(RSA_SPKI)).unwrap(), rsa_key());
}

#[test]
fn a_key_is_written_back_byte_for_byte_as_openssl_wrote_it() {
    for (key, pem) in [
        (rsa_key(), RSA_SPKI),
        (ec_key(), EC_SPKI),
        (ed_key(), ED_SPKI),
    ] {
        assert_eq!(key.to_spki(), der_of(pem), "{key:?}");
        assert_eq!(key.to_pem(), pem, "{key:?}");
    }
    assert_eq!(rsa_key().to_pkcs1(), Some(der_of(RSA_PKCS1_PUBLIC)));
    assert_eq!(ec_key().to_pkcs1(), None);
    assert_eq!(ed_key().to_pkcs1(), None);
}

#[test]
fn an_rsa_public_key_is_read_from_pkcs1_too() {
    assert_eq!(PublicKey::from_pem(RSA_PKCS1_PUBLIC).unwrap(), rsa_key());
    assert_eq!(
        PublicKey::from_pkcs1(&der_of(RSA_PKCS1_PUBLIC)).unwrap(),
        rsa_key()
    );
}

#[test]
fn rfc_8410_s_public_key_is_read() {
    let key = PublicKey::from_pem(RFC8410_PUBLIC).unwrap();
    assert_eq!(key.kind(), KeyKind::Ed25519);
    let Material::Ed25519(bytes) = key.material() else {
        panic!("an Ed25519 key");
    };
    assert_eq!(bytes[..4], [0x19, 0xbf, 0x44, 0x09]);
}

#[test]
fn the_text_a_jwk_thumbprint_hashes_is_written_as_rfc_7638_writes_it() {
    assert_eq!(
        ed_key().to_jwk().unwrap(),
        json(RFC8037)["thumbprint_input"].as_str().unwrap()
    );
    let set = json(RFC7517_A1);
    let rsa = &set["keys"][1];
    let n = rsa["n"].as_str().unwrap();
    let key = PublicKey::rsa(&base64url(n), &base64url("AQAB")).unwrap();
    assert_eq!(
        key.to_jwk().unwrap(),
        format!(r#"{{"e":"AQAB","kty":"RSA","n":"{n}"}}"#)
    );
    let ec = &set["keys"][0];
    let (x, y) = (ec["x"].as_str().unwrap(), ec["y"].as_str().unwrap());
    let point = [vec![4], base64url(x), base64url(y)].concat();
    assert_eq!(
        PublicKey::ec(Curve::P256, &point)
            .unwrap()
            .to_jwk()
            .unwrap(),
        format!(r#"{{"crv":"P-256","kty":"EC","x":"{x}","y":"{y}"}}"#)
    );
}

#[test]
fn a_key_knows_its_kind_its_size_and_its_numbers() {
    let rsa = rsa_key();
    assert_eq!((rsa.kind(), rsa.bits()), (KeyKind::Rsa, 2048));
    let Material::Rsa { modulus, exponent } = rsa.material() else {
        panic!("an RSA key");
    };
    assert_eq!((modulus.len(), exponent), (256, &[1, 0, 1][..]));
    let ec = ec_key();
    assert_eq!((ec.kind(), ec.bits()), (KeyKind::Ec(Curve::P256), 256));
    let Material::Ec { curve, point } = ec.material() else {
        panic!("an EC key");
    };
    assert_eq!((curve, point.len(), point[0]), (Curve::P256, 65, 4));
    let p384 = PublicKey::ec(Curve::P384, &[[4].as_slice(), &[1; 96]].concat()).unwrap();
    assert_eq!((p384.kind(), p384.bits()), (KeyKind::Ec(Curve::P384), 384));
    assert_eq!((ed_key().kind(), ed_key().bits()), (KeyKind::Ed25519, 256));
    let odd = PublicKey::rsa(&[0x01, 0xff, 0xff], &[3]).unwrap();
    assert_eq!(odd.bits(), 17);
    let full = PublicKey::rsa(&[0x80, 0, 0], &[3]).unwrap();
    assert_eq!(full.bits(), 24);
}

#[test]
fn its_debug_shows_its_kind_and_size() {
    assert_eq!(
        format!("{:?}", rsa_key()),
        "PublicKey { kind: Rsa, bits: 2048 }"
    );
}

#[test]
fn an_ed25519_key_is_32_bytes() {
    assert!(PublicKey::ed25519(&[7; 32]).is_ok());
    assert_eq!(reason(PublicKey::ed25519(&[7; 31])), Reason::Invalid);
    assert_eq!(reason(PublicKey::ed25519(&[7; 33])), Reason::Invalid);
}

#[test]
fn an_rsa_key_padded_with_zeros_is_the_same_key_and_no_longer() {
    let key = PublicKey::rsa(&[0, 0, 0xc5, 0x01, 0x02], &[0, 1, 0, 1]).unwrap();
    assert_eq!(
        key,
        PublicKey::rsa(&[0xc5, 0x01, 0x02], &[1, 0, 1]).unwrap()
    );
    assert_eq!(key.bits(), 24);
    assert_eq!(reason(PublicKey::rsa(&[0, 0], &[3])), Reason::Invalid);
    assert_eq!(reason(PublicKey::rsa(&[0xc5], &[0])), Reason::Invalid);
    assert_eq!(reason(PublicKey::rsa(&[0xc5], &[1, 1])), Reason::Invalid);
    assert!(PublicKey::rsa(&[0xc5, 1], &[1, 1]).is_ok());
    assert!(PublicKey::rsa(&vec![0xff; MOST_RSA_BYTES], &[3]).is_ok());
    assert_eq!(
        reason(PublicKey::rsa(&vec![0xff; MOST_RSA_BYTES + 1], &[3])),
        Reason::TooLarge
    );
    let padded = [vec![0; 10], vec![0xff; MOST_RSA_BYTES]].concat();
    assert!(PublicKey::rsa(&padded, &[3]).is_ok());
}

#[test]
fn an_ec_point_is_read_with_both_its_coordinates_at_the_curve_s_length() {
    assert!(PublicKey::ec(Curve::P256, &[[4].as_slice(), &[1; 64]].concat()).is_ok());
    for (point, refused) in [
        ([[2].as_slice(), &[1; 32]].concat(), Reason::Unsupported),
        ([[3].as_slice(), &[1; 32]].concat(), Reason::Unsupported),
        ([[2].as_slice(), &[1; 31]].concat(), Reason::Invalid),
        ([[4].as_slice(), &[1; 63]].concat(), Reason::Invalid),
        ([[4].as_slice(), &[1; 96]].concat(), Reason::Invalid),
        ([[5].as_slice(), &[1; 64]].concat(), Reason::Invalid),
        (vec![], Reason::Invalid),
    ] {
        assert_eq!(
            reason(PublicKey::ec(Curve::P256, &point)),
            refused,
            "{point:02x?}"
        );
    }
}

/// A key's raw form is read by its kind as the reader of that form reads
/// it, and a shared secret is no public key.
#[test]
fn a_raw_key_is_read_by_its_kind() {
    for key in [rsa_key(), ec_key(), ed_key()] {
        let raw = match key.material() {
            Material::Ed25519(raw) => raw.to_vec(),
            Material::Ec { point, .. } => point.to_vec(),
            Material::Rsa { .. } | Material::MlDsa { .. } => key.to_pkcs1().unwrap(),
        };
        assert_eq!(PublicKey::raw(key.kind(), &raw).unwrap(), key);
    }
    let encoded = vec![7; ML_DSA_44_LENGTH];
    assert_eq!(
        PublicKey::raw(KeyKind::MlDsa44, &encoded).unwrap(),
        PublicKey::ml_dsa(KeyKind::MlDsa44, &encoded).unwrap()
    );
    assert_eq!(
        reason(PublicKey::raw(KeyKind::MlDsa65, &encoded)),
        Reason::Invalid
    );
    assert_eq!(
        reason(PublicKey::raw(KeyKind::Shared, b"hunter2")),
        Reason::Unsupported
    );
    assert_eq!(
        reason(PublicKey::raw(KeyKind::Ed25519, &[7; 31])),
        Reason::Invalid
    );
    assert_eq!(
        reason(PublicKey::raw(
            KeyKind::Ec(Curve::P384),
            &ec_key().to_spki()
        )),
        Reason::Invalid
    );
    assert_eq!(
        reason(PublicKey::raw(KeyKind::Rsa, &[0x30, 1])),
        Reason::Encoding
    );
}

/// A `SubjectPublicKeyInfo` of the algorithm `algorithm` and the key `key`.
fn spki(algorithm: &[&[u8]], key: &[u8]) -> Vec<u8> {
    let algorithm = der::write(SEQUENCE, algorithm);
    let key = der::write(BIT_STRING, &[&[0], key]);
    der::write(SEQUENCE, &[&algorithm, &key])
}

#[test]
fn an_rsa_key_s_parameters_are_null_or_left_out() {
    let pkcs1 = rsa_key().to_pkcs1().unwrap();
    let rsa = oid(der::RSA_ENCRYPTION);
    assert_eq!(
        PublicKey::from_spki(&spki(&[&rsa], &pkcs1)).unwrap(),
        rsa_key()
    );
    assert_eq!(
        PublicKey::from_spki(&spki(&[&rsa, &[0x05, 0]], &pkcs1)).unwrap(),
        rsa_key()
    );
    assert_eq!(
        reason(PublicKey::from_spki(&spki(&[&rsa, &[0x05, 1, 0]], &pkcs1))),
        Reason::Encoding
    );
    assert_eq!(
        reason(PublicKey::from_spki(&spki(
            &[&rsa, &[0x05, 0], &[0x05, 0]],
            &pkcs1
        ))),
        Reason::Encoding
    );
}

#[test]
fn a_subject_public_key_info_that_is_not_one_of_these_is_refused() {
    let ed = oid(der::ED25519);
    let ec = oid(der::EC_PUBLIC_KEY);
    let point = [[4].as_slice(), &[1; 64]].concat();
    let pss = oid(&[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x0a]);
    let p521 = oid(&[0x2b, 0x81, 0x04, 0x00, 0x23]);
    let good = spki(&[&ed], &[7; 32]);
    assert!(PublicKey::from_spki(&good).is_ok());
    let cases = [
        (spki(&[&ed, &[0x05, 0]], &[7; 32]), Reason::Encoding),
        (
            spki(&[&ec, &oid(der::P256), &[0x05, 0]], &point),
            Reason::Encoding,
        ),
        (spki(&[&ec], &point), Reason::Encoding),
        (spki(&[&ec, &p521], &point), Reason::Unsupported),
        (spki(&[&pss], &[7; 32]), Reason::Unsupported),
        (spki(&[], &[7; 32]), Reason::Encoding),
        (spki(&[&ed], &[7; 31]), Reason::Invalid),
        ([good.as_slice(), &[0]].concat(), Reason::Encoding),
        (good[..good.len() - 1].to_vec(), Reason::Encoding),
        (vec![], Reason::Encoding),
    ];
    for (der, refused) in cases {
        assert_eq!(reason(PublicKey::from_spki(&der)), refused, "{der:02x?}");
    }
    let mut unused = good.clone();
    unused[11] = 1;
    assert_eq!(reason(PublicKey::from_spki(&unused)), Reason::Encoding);
    let no_key = der::write(SEQUENCE, &[&der::write(SEQUENCE, &[&ed])]);
    assert_eq!(reason(PublicKey::from_spki(&no_key)), Reason::Encoding);
    let trailing = der::write(
        SEQUENCE,
        &[
            &der::write(SEQUENCE, &[&ed]),
            &der::write(BIT_STRING, &[&[0], &[7; 32]]),
            &[0x05, 0],
        ],
    );
    assert_eq!(reason(PublicKey::from_spki(&trailing)), Reason::Encoding);
}

#[test]
fn a_pkcs1_key_that_is_not_two_numbers_is_refused() {
    let one = der::integer(&[0xc5]);
    let two = der::integer(&[3]);
    let read = |parts: &[&[u8]]| PublicKey::from_pkcs1(&der::write(SEQUENCE, parts));
    assert!(read(&[&one, &two]).is_ok());
    assert_eq!(reason(read(&[&one])), Reason::Encoding);
    assert_eq!(reason(read(&[&one, &two, &two])), Reason::Encoding);
    assert_eq!(reason(read(&[&one, &[0x04, 1, 3]])), Reason::Encoding);
    assert_eq!(reason(read(&[&[0x02, 1, 0x80], &two])), Reason::Encoding);
    assert_eq!(reason(PublicKey::from_pkcs1(&[0x31, 0])), Reason::Encoding);
}

#[test]
fn anything_longer_than_a_key_is_refused_before_it_is_read() {
    let long = vec![0; MOST_KEY_BYTES + 1];
    assert_eq!(reason(PublicKey::from_spki(&long)), Reason::TooLarge);
    assert_eq!(reason(PublicKey::from_pkcs1(&long)), Reason::TooLarge);
    let most = vec![0; MOST_KEY_BYTES];
    assert_eq!(reason(PublicKey::from_spki(&most)), Reason::Encoding);
    assert_eq!(reason(PublicKey::from_pkcs1(&most)), Reason::Encoding);
    let text = " ".repeat(MOST_TEXT_BYTES + 1);
    assert_eq!(reason(PublicKey::from_pem(&text)), Reason::TooLarge);
    let padded = format!("{RSA_SPKI}{}", " ".repeat(MOST_TEXT_BYTES - RSA_SPKI.len()));
    assert!(PublicKey::from_pem(&padded).is_ok());
}

#[test]
fn a_block_of_another_label_is_not_a_public_key() {
    assert_eq!(
        reason(PublicKey::from_pem(&armoured("PRIVATE KEY", "AAEC"))),
        Reason::Armour
    );
    assert_eq!(reason(PublicKey::from_pem("not a key")), Reason::Armour);
    assert_eq!(
        reason(PublicKey::from_pem(&armoured("PUBLIC KEY", "AAEC"))),
        Reason::Encoding
    );
}

#[test]
fn a_curve_is_read_from_its_object_identifier_and_written_back() {
    for curve in [Curve::P256, Curve::P384] {
        assert_eq!(curve_of(curve_oid(curve)).unwrap(), curve);
    }
    assert_eq!(reason(curve_of(der::ED25519)), Reason::Unsupported);
}

#[test]
fn leading_zeros_are_taken_off() {
    assert_eq!(significant(&[0, 0, 1, 0]), [1, 0]);
    assert_eq!(significant(&[0, 0]), &[] as &[u8]);
    assert_eq!(significant(&[]), &[] as &[u8]);
}

/// The RSA key of `bits` bits, its modulus all ones but its last byte,
/// which is `last`, and the exponent `exponent`.
fn sized(bits: usize, last: u8, exponent: &[u8]) -> PublicKey {
    let mut modulus = vec![0xff; bits.div_ceil(8)];
    modulus[0] = u8::MAX.wrapping_shr(u32::try_from(bits.wrapping_neg() % 8).unwrap());
    *modulus.last_mut().unwrap() = last;
    PublicKey::rsa(&modulus, exponent).unwrap()
}

#[test]
fn an_rsa_key_is_taken_within_its_bounds_alone() {
    let f4 = [1, 0, 1];
    assert!(sized(2048, 0xff, &f4).takes());
    assert!(sized(8192, 0xff, &f4).takes());
    assert!(!sized(2047, 0xff, &f4).takes());
    assert!(!sized(8193, 0xff, &f4).takes());
    assert!(!sized(2048, 0xfe, &f4).takes());
    assert!(sized(2048, 0xff, &[3]).takes());
    assert!(sized(2048, 0xff, &[1, 0xff, 0xff, 0xff, 0xff]).takes());
    for exponent in [
        &[1][..],
        &[2],
        &[1, 0, 0],
        &[2, 0, 0, 0, 1],
        &[1, 0, 0, 0, 0, 0, 0, 0, 1],
    ] {
        assert!(!sized(2048, 0xff, exponent).takes(), "{exponent:?}");
    }
    assert!(sized(1024, 0xff, &f4).takes_from(1024));
    assert!(!sized(1023, 0xff, &f4).takes_from(1024));
    assert!(!sized(2048, 0xff, &f4).takes_from(2049));
    assert!(ed_key().takes());
    assert!(ec_key().takes_from(usize::MAX));
}

#[test]
fn an_ml_dsa_key_is_read_from_the_spki_openssl_writes_and_written_back_byte_for_byte() {
    for (pem, (kind, length)) in crate::testing::ML_DSA_SPKI.into_iter().zip([
        (KeyKind::MlDsa44, crate::ML_DSA_44_LENGTH),
        (KeyKind::MlDsa65, crate::ML_DSA_65_LENGTH),
        (KeyKind::MlDsa87, crate::ML_DSA_87_LENGTH),
    ]) {
        let key = PublicKey::from_pem(pem).unwrap();
        assert_eq!((key.kind(), key.bits()), (kind, length.saturating_mul(8)));
        assert_eq!(key.to_spki(), der_of(pem));
        assert_eq!(key.to_pem(), pem);
        assert_eq!(key.to_jwk(), None);
        assert_eq!(key.to_pkcs1(), None);
        assert!(key.takes());
        let Material::MlDsa {
            kind: named,
            key: bytes,
        } = key.material()
        else {
            panic!("an ML-DSA key");
        };
        assert_eq!((named, bytes.len()), (kind, length));
        assert_eq!(PublicKey::ml_dsa(kind, bytes), Ok(key.clone()));
        assert_eq!(
            format!("{key:?}"),
            format!(
                "PublicKey {{ kind: {kind:?}, bits: {} }}",
                length.saturating_mul(8)
            )
        );
    }
}

#[test]
fn an_ml_dsa_key_is_as_long_as_its_parameter_set_s_and_of_one() {
    assert_eq!(
        PublicKey::ml_dsa(KeyKind::MlDsa44, &[1; 1311]).map_err(|error| error.reason()),
        Err(Reason::Invalid)
    );
    assert_eq!(
        PublicKey::ml_dsa(KeyKind::MlDsa65, &[1; 1312]).map_err(|error| error.reason()),
        Err(Reason::Invalid)
    );
    assert_eq!(
        PublicKey::ml_dsa(KeyKind::Ed25519, &[1; 32]).map_err(|error| error.reason()),
        Err(Reason::Unsupported)
    );
    // RFC 9881 writes no parameters, and a key written with some is not one.
    let pem = crate::testing::ML_DSA_SPKI[0];
    let der = der_of(pem);
    let mut with_null = der.clone();
    // The algorithm's SEQUENCE of 11 bytes, then the outer length.
    assert_eq!(&der[4..6], &[0x30, 0x0b]);
    with_null[5] = 0x0d;
    with_null.splice(17..17, [0x05, 0x00]);
    with_null[3] = with_null[3].saturating_add(2);
    assert_eq!(
        PublicKey::from_spki(&with_null).map_err(|error| error.reason()),
        Err(Reason::Encoding)
    );
}
