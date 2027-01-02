use super::*;

/// The 32 bytes `hex` writes.
fn point(hex: &str) -> Vec<u8> {
    lunarlight_encoding::decode_hex(hex).unwrap()
}

/// `point` with the sign of its `x` set.
fn signed(mut point: Vec<u8>) -> Vec<u8> {
    *point.last_mut().unwrap() |= 0x80;
    point
}

#[test]
fn every_point_of_small_order_is_weak_with_either_sign() {
    let small = [
        // The neutral point, of order one.
        "0100000000000000000000000000000000000000000000000000000000000000",
        // Of order two.
        "ecffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff7f",
        // Of order four.
        "0000000000000000000000000000000000000000000000000000000000000000",
        // Of order eight.
        "26e8958fc2b227b045c3f489f2ef98f0d5dfac05d3c63339b13802886d53fc05",
        "c7176a703d4dd84fba3c0b760d10670f2a2053fa2c39ccc64ec7fd7792ac037a",
    ];
    for hex in small {
        assert!(ed25519_weak(&point(hex)), "{hex}");
        assert!(ed25519_weak(&signed(point(hex))), "{hex} signed");
    }
}

#[test]
fn a_coordinate_that_is_not_reduced_is_weak() {
    for hex in [
        // The prime, a second spelling of 0.
        "edffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff7f",
        // The prime and one, a second spelling of 1.
        "eeffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff7f",
        // The largest the bytes write.
        "ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff7f",
    ] {
        assert!(ed25519_weak(&point(hex)), "{hex}");
        assert!(ed25519_weak(&signed(point(hex))), "{hex} signed");
    }
}

#[test]
fn a_point_of_large_order_written_canonically_is_not_weak() {
    for hex in [
        // RFC 8032's first public key (section 7.1).
        "d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a",
        // The base point.
        "5866666666666666666666666666666666666666666666666666666666666666",
        // Next to the points above: y is 2, and the prime less two.
        "0200000000000000000000000000000000000000000000000000000000000000",
        "ebffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff7f",
        // The bytes of y = 0 with a byte in the middle set.
        "0000000000000000000000000000000100000000000000000000000000000000",
        // Those of the prime less one with a byte in the middle cleared.
        "ecffffffffffffffffffffffffffff00ffffffffffffffffffffffffffffff7f",
    ] {
        assert!(!ed25519_weak(&point(hex)), "{hex}");
    }
}

#[test]
fn bytes_of_another_length_are_no_point_and_left_to_the_library() {
    assert!(!ed25519_weak(&[]));
    assert!(!ed25519_weak(&[0; 31]));
    assert!(!ed25519_weak(&[0; 33]));
}
