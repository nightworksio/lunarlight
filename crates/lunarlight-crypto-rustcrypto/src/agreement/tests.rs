use lunarlight_testkit::answered;

use super::*;
use crate::testing::{base64url, pure};

/// The browser's key pair of RFC 8291, section 5.
const RECEIVER: &str = "q1dXpw3UpT5VOmu_cf_v6ih07Aems3njxI-JWgLcM94";
const RECEIVER_PUBLIC: &str =
    "BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4";

/// The sender's key pair of the same section.
const SENDER: &str = "yfWPiYE-n46HLnH0KqZOF1fJJU3MYrct3AELtAQ-oRw";
const SENDER_PUBLIC: &str =
    "BP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27mlmlMoZIIgDll6e3vCYLocInmYWAmS6TlzAC8wEqKK6PBru3jl7A8";

/// The secret the two agree, as its appendix A prints it.
const AGREED: &str = "kyrL1jIIOHEzg3sM2ZWRHDRB62YACZhhSlknJ672kSs";

fn private(written: &str) -> AgreementPrivateKey {
    AgreementPrivateKey::new(&Secret::named("ECDH", base64url(written))).unwrap()
}

fn public(written: &str) -> AgreementPublicKey {
    AgreementPublicKey::from_base64url(written).unwrap()
}

#[test]
fn both_sides_agree_the_secret_rfc_8291_prints() {
    let crypto = RustCrypto::verifying();
    let one = crypto
        .agreed(&private(SENDER), &public(RECEIVER_PUBLIC))
        .unwrap();
    let other = crypto
        .agreed(&private(RECEIVER), &public(SENDER_PUBLIC))
        .unwrap();
    assert_eq!(one.expose().as_slice(), base64url(AGREED));
    assert_eq!(other.expose(), one.expose());
    let through = answered(pure().agree(&private(SENDER), &public(RECEIVER_PUBLIC)));
    assert_eq!(through.unwrap().unwrap().expose(), one.expose());
}

#[test]
fn a_private_key_has_the_public_half_rfc_8291_prints() {
    let crypto = RustCrypto::verifying();
    assert_eq!(
        crypto.agreement_public_half(&private(SENDER)).unwrap(),
        public(SENDER_PUBLIC)
    );
    let through = answered(pure().agreement_public(&private(RECEIVER)));
    assert_eq!(through.unwrap().unwrap(), public(RECEIVER_PUBLIC));
}

#[test]
fn a_point_off_the_curve_or_a_scalar_outside_it_is_refused() {
    let crypto = RustCrypto::verifying();
    let refused = CryptoError::Refused {
        name: Some("ECDH".to_owned()),
    };
    let mut off = *public(RECEIVER_PUBLIC).as_bytes();
    off[64] ^= 1;
    let off = AgreementPublicKey::new(&off).unwrap();
    assert_eq!(crypto.agreed(&private(SENDER), &off).unwrap_err(), refused);
    let zero = AgreementPrivateKey::new(&Secret::named("ECDH", vec![0; 32])).unwrap();
    let past = AgreementPrivateKey::new(&Secret::named("ECDH", vec![0xff; 32])).unwrap();
    for key in [&zero, &past] {
        assert_eq!(crypto.agreement_public_half(key).unwrap_err(), refused);
        assert_eq!(
            crypto.agreed(key, &public(RECEIVER_PUBLIC)).unwrap_err(),
            refused
        );
    }
}
