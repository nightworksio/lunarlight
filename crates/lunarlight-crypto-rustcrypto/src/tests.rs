use lunarlight_testkit::FakeRandom;

use super::*;

#[cfg(feature = "rsa")]
#[test]
fn nothing_of_the_source_of_random_bytes_is_shown() {
    let shown = format!("{:?}", RustCrypto::new(FakeRandom::of([1, 2, 3])));
    assert_eq!(
        shown,
        "RustCrypto { rsa: Rsa { kept: 0, most: 16, fewest_bits: 2048, .. }, .. }"
    );
    assert_eq!(format!("{:?}", RustCrypto::verifying()), shown);
}

#[test]
fn it_hands_back_the_source_it_was_made_with() {
    use lunarlight_rand::Random as _;
    let pure = RustCrypto::new(FakeRandom::of([9, 8]));
    assert_eq!(pure.random().bytes(2).unwrap(), [9, 8]);
    let () = *RustCrypto::verifying().random();
}
