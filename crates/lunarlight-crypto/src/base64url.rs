//! base64url without padding, written in its one spelling and read in that
//! spelling alone.

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;

use crate::encoding::{decoded, decoded_into};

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
    decoded(&URL_SAFE_NO_PAD, text)
}

/// The bytes `text` writes in base64url without padding, written at the
/// start of `into`, and how many there are: what [`decode_base64url`]
/// reads, read as strictly, without a byte allocated.
///
/// Nothing where `text` is not base64url without padding as an encoder
/// writes it, or where its bytes do not fit in `into`. A buffer of exactly
/// as many bytes as `text` writes is enough. Where the answer is nothing,
/// `into` may hold part of the bytes, so it is read only up to the length
/// answered.
///
/// ```
/// let mut challenge = [0_u8; 2];
/// assert_eq!(lunarlight_crypto::decode_base64url_into("-_8", &mut challenge), Some(2));
/// assert_eq!(challenge, [0xfb, 0xff]);
/// assert_eq!(lunarlight_crypto::decode_base64url_into("-_8=", &mut challenge), None);
/// ```
#[must_use]
pub fn decode_base64url_into(text: &str, into: &mut [u8]) -> Option<usize> {
    decoded_into(&URL_SAFE_NO_PAD, text, into)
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

    #[test]
    fn base64url_is_read_into_a_buffer_of_exactly_its_length_and_no_shorter() {
        for bytes in [&b""[..], b"a", b"ab", b"abc", b"abcd", &[0xfb, 0xef, 0xbe]] {
            let text = encode_base64url(bytes);
            let mut exact = vec![0; bytes.len()];
            assert_eq!(decode_base64url_into(&text, &mut exact), Some(bytes.len()));
            assert_eq!(exact, bytes);
            let mut roomy = [0x55; 8];
            assert_eq!(decode_base64url_into(&text, &mut roomy), Some(bytes.len()));
            assert_eq!(roomy.get(..bytes.len()), Some(bytes));
            if let Some(short) = bytes.len().checked_sub(1) {
                let mut short = vec![0; short];
                assert_eq!(decode_base64url_into(&text, &mut short), None, "{text}");
            }
        }
        let mut room = [0; 8];
        for text in ["-_8=", "+/8", "-_9", "A", "a b"] {
            assert_eq!(decode_base64url_into(text, &mut room), None, "{text}");
        }
    }
}
