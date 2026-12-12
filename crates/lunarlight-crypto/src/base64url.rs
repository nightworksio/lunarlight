//! base64url without padding, read in the one spelling it is written in.

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;

/// The bytes `text` writes in base64url without padding, where it writes
/// them as an encoder does: no padding, no other character, and no bit set
/// past the last byte. Each value then has one spelling, so a token, a
/// challenge or a credential's id compared as text is compared as its
/// bytes, and none is taken under a second spelling a signature does not
/// cover.
#[must_use]
pub fn decode_base64url(text: &str) -> Option<Vec<u8>> {
    // The engine refuses padding, a length no bytes have, and a bit set past
    // the last byte.
    URL_SAFE_NO_PAD.decode(text).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64url_is_read_in_its_one_spelling() {
        assert_eq!(decode_base64url("-_8"), Some(vec![0xfb, 0xff]));
        assert_eq!(decode_base64url(""), Some(Vec::new()));
        for text in ["-_8=", "+/8", "-_9", "A", "a b"] {
            assert_eq!(decode_base64url(text), None, "{text}");
        }
    }
}
