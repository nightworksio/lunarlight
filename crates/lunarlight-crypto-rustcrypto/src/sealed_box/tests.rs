use lunarlight_testkit::vectors::{hex, unhex};
use lunarlight_testkit::{FakeRandom, answered};

use super::*;
use crate::testing::pure;

/// Bob's private key of RFC 7748, section 6.1.
const BOB: &str = "5dab087e624a8a4b79e17f8b83800ee66f3bb1292618b6fd1c2f8b27ff88e0eb";
/// Its public half, as the RFC prints it.
const BOB_PUBLIC: &str = "de9edb7d7b7dc1b4d35b61c2ece435373f8343c85b78674dadfc7e146f882b4f";
/// Alice's private key of the same section, drawn as the box's own.
const ALICE: &str = "77076d0a7318a57d3c16c17251b26645df4c2f87ebc0992ab177fba51db92c2a";
/// Its public half, as the RFC prints it.
const ALICE_PUBLIC: &str = "8520f0098930a754748b7ddcb43ef75a0dbf3a0d26381af4eba4a98eaa9b4e6a";

/// `a value only its recipient opens` sealed for Bob by libsodium's
/// `crypto_box_easy`, with Alice's key as the box's own, and opened by its
/// `crypto_box_seal_open`.
const SEALED_BY_LIBSODIUM: &str = concat!(
    "8520f0098930a754748b7ddcb43ef75a0dbf3a0d26381af4eba4a98eaa9b4e6a",
    "6f608b03b54895348df52d959ae47699",
    "c627daa7848d6671bf082703cd125d384f2a3b15d53670a1974a92f276c43a77",
);

fn bob() -> BoxPrivateKey {
    BoxPrivateKey::new(&Secret::named("BOB", unhex(BOB).unwrap())).unwrap()
}

fn bob_public() -> BoxPublicKey {
    BoxPublicKey::new(&unhex(BOB_PUBLIC).unwrap()).unwrap()
}

/// An implementation that draws Alice's key and nothing more.
fn alice() -> RustCrypto<FakeRandom> {
    RustCrypto::new(FakeRandom::of(unhex(ALICE).unwrap()))
}

#[test]
fn a_box_is_sealed_as_libsodium_seals_it_and_one_it_sealed_opens_here() {
    let sealed = alice()
        .sealed_box(&bob_public(), b"a value only its recipient opens")
        .unwrap();
    assert_eq!(hex(&sealed), SEALED_BY_LIBSODIUM);
    assert_eq!(sealed.capacity(), sealed.len());
    let opened = RustCrypto::verifying()
        .opened_box(&bob(), &unhex(SEALED_BY_LIBSODIUM).unwrap())
        .unwrap();
    assert_eq!(
        opened.expose().as_slice(),
        b"a value only its recipient opens"
    );
    assert_eq!(opened.name(), None);
}

#[test]
fn a_box_opens_under_its_private_half_alone_and_each_seal_is_new() {
    let pure = pure();
    let value = b"https://hooks.example/1/canary";
    let sealed = pure.sealed_box(&bob_public(), value).unwrap();
    let again = pure.sealed_box(&bob_public(), value).unwrap();
    assert_ne!(sealed, again);
    assert_eq!(sealed.len(), value.len() + BOX_SEAL_BYTES);
    assert_eq!(pure.opened_box(&bob(), &sealed).unwrap().expose(), value);
    assert_eq!(pure.opened_box(&bob(), &again).unwrap().expose(), value);
    assert!(!String::from_utf8_lossy(&sealed).contains("canary"));
    let other = BoxPrivateKey::new(&Secret::named("OTHER", vec![8; 32])).unwrap();
    assert_eq!(
        pure.opened_box(&other, &sealed).unwrap_err(),
        CryptoError::Unsealed {
            name: Some("OTHER".to_owned())
        }
    );
}

#[test]
fn a_box_changed_anywhere_or_cut_short_does_not_open() {
    let sealed = unhex(SEALED_BY_LIBSODIUM).unwrap();
    let refused = Err(CryptoError::Unsealed {
        name: Some("BOB".to_owned()),
    });
    let open = |sealed: &[u8]| {
        RustCrypto::verifying()
            .opened_box(&bob(), sealed)
            .map(|plain| plain.expose().clone())
    };
    for at in [0, 31, 32, 47, 48, sealed.len() - 1] {
        let mut changed = sealed.clone();
        changed[at] ^= 1;
        assert_eq!(open(&changed), refused, "{at}");
    }
    assert_eq!(open(&sealed[..sealed.len() - 1]), refused);
    assert_eq!(open(&sealed[..BOX_SEAL_BYTES - 1]), refused);
    assert_eq!(open(&sealed[..BOX_KEY_LENGTH]), refused);
    assert_eq!(open(&[]), refused);
    let mut small = sealed.clone();
    small[..BOX_KEY_LENGTH].fill(0);
    assert_eq!(open(&small), refused, "an ephemeral key of small order");
}

#[test]
fn an_empty_value_is_a_box_of_its_overhead_alone() {
    let sealed = alice().sealed_box(&bob_public(), b"").unwrap();
    assert_eq!(sealed.len(), BOX_SEAL_BYTES);
    assert_eq!(hex(&sealed[..BOX_KEY_LENGTH]), ALICE_PUBLIC);
    let opened = RustCrypto::verifying().opened_box(&bob(), &sealed).unwrap();
    assert_eq!(opened.expose().as_slice(), b"");
}

#[test]
fn nothing_is_sealed_for_a_point_of_small_order_or_without_random_bytes() {
    for point in [
        [0; 32],
        {
            let mut one = [0; 32];
            one[0] = 1;
            one
        },
        {
            let mut high = [0; 32];
            high[31] = 0x80;
            high
        },
    ] {
        assert_eq!(
            alice().sealed_box(&BoxPublicKey::from(point), b"x"),
            Err(CryptoError::Refused { name: None }),
            "{point:?}"
        );
    }
    let short = RustCrypto::new(FakeRandom::of(vec![0; BOX_KEY_LENGTH - 1]));
    assert_eq!(
        short.sealed_box(&bob_public(), b"x"),
        Err(CryptoError::Unsealable { name: None })
    );
}

#[test]
fn a_public_half_is_the_one_rfc_7748_prints() {
    assert_eq!(
        hex(RustCrypto::verifying().box_public_half(&bob()).as_bytes()),
        BOB_PUBLIC
    );
    let alice = BoxPrivateKey::new(&Secret::new(unhex(ALICE).unwrap())).unwrap();
    assert_eq!(
        hex(RustCrypto::verifying().box_public_half(&alice).as_bytes()),
        ALICE_PUBLIC
    );
}

#[test]
fn the_port_answers_as_the_plain_methods_do() {
    let pure = alice();
    let public = answered(pure.box_public(&bob())).unwrap().unwrap();
    assert_eq!(public, bob_public());
    let sealed = answered(pure.seal_box(&public, b"a value only its recipient opens"))
        .unwrap()
        .unwrap();
    assert_eq!(hex(&sealed), SEALED_BY_LIBSODIUM);
    let opened = answered(pure.open_box(&bob(), &sealed)).unwrap().unwrap();
    assert_eq!(
        opened.expose().as_slice(),
        b"a value only its recipient opens"
    );
}
