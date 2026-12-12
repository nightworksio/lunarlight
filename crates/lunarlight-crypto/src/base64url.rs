//! base64url without padding, written in its one spelling and read in that
//! spelling alone.

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;

/// `bytes` in base64url without padding: the one spelling
/// [`decode_base64url`] reads back, as a JWS, a JWK and Web Push write
/// bytes.
#[must_use]
pub fn encode_base64url(bytes: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}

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
    fn base64url_is_written_without_padding_in_the_url_alphabet() {
        assert_eq!(encode_base64url(&[0xfb, 0xff]), "-_8");
        assert_eq!(encode_base64url(&[]), "");
        assert_eq!(encode_base64url(b"any"), "YW55");
        for bytes in [&b""[..], b"a", b"ab", b"abc", &[0xfb, 0xef, 0xbe]] {
            assert_eq!(
                decode_base64url(&encode_base64url(bytes)).as_deref(),
                Some(bytes)
            );
        }
    }

    #[test]
    fn base64url_is_read_in_its_one_spelling() {
        assert_eq!(decode_base64url("-_8"), Some(vec![0xfb, 0xff]));
        assert_eq!(decode_base64url(""), Some(Vec::new()));
        for text in ["-_8=", "+/8", "-_9", "A", "a b"] {
            assert_eq!(decode_base64url(text), None, "{text}");
        }
    }
}
