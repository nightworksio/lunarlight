use lunarlight_testkit::vectors::unhex;

use super::*;

/// The key of RFC 8032's first test, what it signs here, and its signature.
const KEY: &str = "d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a";
const MESSAGE: &[u8] = b"the message";
const SIGNATURE: &str = "cb76cfae5356c473f4ea90126a34d008c5311d0fc954954e1f0d63f0858ddcae\
                         41a1d0bff22a99377df3ab57f4fd1d625fa4a512d0ad9f63d6332007d3366b0e";

/// A key, a message and a signature, in hexadecimal, that a verifier which
/// reads points leniently and checks `sB = R + hA` takes, and a strict one
/// does not. Each was made by RFC 8032's own arithmetic.
const LENIENT: [(&str, &str, &str, &str); 11] = [
    (
        "scalar-not-reduced",
        "d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a",
        "746865206d657373616765",
        "cb76cfae5356c473f4ea90126a34d008c5311d0fc954954e1f0d63f0858ddcae\
         2e75c61c0d8eab8f5390a3fad2f7fc765fa4a512d0ad9f63d6332007d3366b1e",
    ),
    (
        "key-of-order-1",
        "0100000000000000000000000000000000000000000000000000000000000000",
        "746865206d6573736167652030",
        "b862409fb5c4c4123df2abf7462b88f041ad36dd6864ce872fd5472be363c5b1\
         0700000000000000000000000000000000000000000000000000000000000000",
    ),
    (
        "key-of-order-2",
        "ecffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff7f",
        "746865206d6573736167652030",
        "b862409fb5c4c4123df2abf7462b88f041ad36dd6864ce872fd5472be363c5b1\
         0700000000000000000000000000000000000000000000000000000000000000",
    ),
    (
        "key-of-order-4",
        "0000000000000000000000000000000000000000000000000000000000000000",
        "746865206d6573736167652034",
        "b862409fb5c4c4123df2abf7462b88f041ad36dd6864ce872fd5472be363c5b1\
         0700000000000000000000000000000000000000000000000000000000000000",
    ),
    (
        "key-of-order-8",
        "c7176a703d4dd84fba3c0b760d10670f2a2053fa2c39ccc64ec7fd7792ac037a",
        "746865206d6573736167652030",
        "b862409fb5c4c4123df2abf7462b88f041ad36dd6864ce872fd5472be363c5b1\
         0700000000000000000000000000000000000000000000000000000000000000",
    ),
    (
        "point-of-small-order",
        "d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a",
        "746865206d657373616765",
        "0100000000000000000000000000000000000000000000000000000000000000\
         9ae37b1ae449384a9e383569d10a4caf0964426c7c884e50ac8673b84a321006",
    ),
    (
        "key-not-reduced",
        "eeffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff7f",
        "746865206d6573736167652030",
        "b862409fb5c4c4123df2abf7462b88f041ad36dd6864ce872fd5472be363c5b1\
         0700000000000000000000000000000000000000000000000000000000000000",
    ),
    (
        "key-zero-with-sign",
        "0100000000000000000000000000000000000000000000000000000000000080",
        "746865206d6573736167652030",
        "b862409fb5c4c4123df2abf7462b88f041ad36dd6864ce872fd5472be363c5b1\
         0700000000000000000000000000000000000000000000000000000000000000",
    ),
    (
        "key-not-reduced-of-order-4",
        "edffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff7f",
        "746865206d6573736167652030",
        "b862409fb5c4c4123df2abf7462b88f041ad36dd6864ce872fd5472be363c5b1\
         0700000000000000000000000000000000000000000000000000000000000000",
    ),
    (
        "point-not-reduced",
        "d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a",
        "746865206d657373616765",
        "eeffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff7f\
         05ff8d9e1abad0e49f00e70b51988dc29a8df32419c8127a08db8b031f677707",
    ),
    (
        "key-not-a-point",
        "0200000000000000000000000000000000000000000000000000000000000000",
        "746865206d657373616765",
        "cb76cfae5356c473f4ea90126a34d008c5311d0fc954954e1f0d63f0858ddcae\
         41a1d0bff22a99377df3ab57f4fd1d625fa4a512d0ad9f63d6332007d3366b0e",
    ),
];

fn key(hex: &str) -> [u8; ED25519_LENGTH] {
    unhex(hex).unwrap().try_into().unwrap()
}

#[test]
fn a_signature_holds_over_its_message_under_its_key_and_no_other() {
    let signature = unhex(SIGNATURE).unwrap();
    assert!(holds(&key(KEY), MESSAGE, &signature));
    assert!(!holds(&key(KEY), b"the massage", &signature));
    let mut other = key(KEY);
    other[0] ^= 1;
    assert!(!holds(&other, MESSAGE, &signature));
    for at in [0, 31, 32, 63] {
        let mut changed = signature.clone();
        changed[at] ^= 1;
        assert!(!holds(&key(KEY), MESSAGE, &changed), "{at}");
    }
}

#[test]
fn a_signature_of_another_length_is_none() {
    let signature = unhex(SIGNATURE).unwrap();
    assert!(!holds(&key(KEY), MESSAGE, &signature[..63]));
    assert!(!holds(&key(KEY), MESSAGE, &[&signature[..], &[0]].concat()));
    assert!(!holds(&key(KEY), MESSAGE, &[]));
}

#[test]
fn what_a_lenient_verifier_takes_is_refused() {
    for (name, public, message, signature) in LENIENT {
        assert!(
            !holds(
                &key(public),
                &unhex(message).unwrap(),
                &unhex(signature).unwrap()
            ),
            "{name}"
        );
    }
}

#[test]
fn a_coordinate_is_canonical_below_the_prime_whatever_the_sign_bit_says() {
    let prime_less = |less: u8, sign: u8| {
        let mut point = [0xff; ED25519_LENGTH];
        point[0] = 0xed - less;
        point[31] = 0x7f | sign;
        point
    };
    for sign in [0, 0x80] {
        assert!(canonical(&prime_less(1, sign)), "the prime less one");
        assert!(!canonical(&prime_less(0, sign)), "the prime");
        let mut most = [0xff; ED25519_LENGTH];
        most[31] = 0x7f | sign;
        assert!(!canonical(&most), "2^255 - 1");
        let mut above = prime_less(0, sign);
        above[0] = 0xee;
        assert!(!canonical(&above), "the prime and one");
        // The first byte is large, and a byte above it is not at its most.
        for at in [1, 15, 30] {
            let mut below = most;
            below[at] = 0xfe;
            assert!(canonical(&below), "{at}");
        }
        let mut below = most;
        below[31] = 0x7e | sign;
        assert!(canonical(&below), "the last byte");
        let mut low = [0; ED25519_LENGTH];
        low[0] = 0xff;
        low[31] = sign;
        assert!(canonical(&low));
    }
    assert!(canonical(&key(KEY)));
}
