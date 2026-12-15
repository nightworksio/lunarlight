use lunarlight_crypto_rustcrypto::RSA_DRAWN_BITS;

use super::*;

#[test]
fn aws_lc_draws_each_size_that_is_drawn_and_no_other() {
    assert_eq!(RSA_SIZES.map(|(bits, _)| bits), RSA_DRAWN_BITS);
    for (bits, size) in RSA_SIZES {
        assert_eq!(size.len() * 8, bits, "{bits}");
    }
}
