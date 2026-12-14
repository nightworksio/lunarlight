//! Standard base64 and hexadecimal, beside base64url: each written in one
//! spelling, and read back as strictly as it is written.
//!
//! A value that is kept, compared or signed as text has to be the same
//! text each time, so every reader here refuses what an encoder would not
//! have written: a missing pad, a space, a line end, a character of another
//! alphabet, and a bit set past the last byte. Hexadecimal is the one
//! exception that is read in either case, since a digest or a fingerprint
//! is handed out in both, and the case of a digit says nothing of the bytes;
//! [`is_lower_hex`] tells the one spelling where a value must have it.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;

/// `bytes` in standard base64 (RFC 4648, section 4) with its padding: the
/// one spelling [`decode_base64`] reads back, as a PEM body, a certificate
/// carried in a header and most kept secrets are written.
#[must_use]
pub fn encode_base64(bytes: &[u8]) -> String {
    STANDARD.encode(bytes)
}

/// The bytes `text` writes in standard base64, where it writes them as an
/// encoder does: padded to a whole number of groups of four, no character
/// outside the alphabet, no space or line end, and no bit set past the last
/// byte. A value then has one spelling, so none is taken under a second one
/// that a signature or a stored copy does not cover.
#[must_use]
pub fn decode_base64(text: &str) -> Option<Vec<u8>> {
    // The engine requires the padding an encoder writes, and refuses a bit
    // set past the last byte and every character outside its alphabet.
    STANDARD.decode(text).ok()
}

/// `bytes` as hexadecimal digits in lower case, two to a byte, as a digest
/// is written.
#[must_use]
pub fn encode_hex(bytes: &[u8]) -> String {
    base16ct::lower::encode_string(bytes)
}

/// The bytes `text` writes as hexadecimal digits, two to a byte, in either
/// case: an even number of digits and nothing else, no `0x`, no space and no
/// separator. Its digits are read in the same time whatever they are, so
/// reading a key or a signature before it is compared tells no timer what it
/// holds.
#[must_use]
pub fn decode_hex(text: &str) -> Option<Vec<u8>> {
    base16ct::mixed::decode_vec(text).ok()
}

/// Whether every character of `text` is a hexadecimal digit in lower case,
/// as [`encode_hex`] writes them, a digest's and a commit's names are
/// written and W3C Trace Context writes a `traceparent`'s fields: where a
/// value has one spelling, a digit in upper case is another value's, or
/// none. An empty text is, as it holds no other; a caller that wants a
/// length asks for it beside.
#[must_use]
pub fn is_lower_hex(text: &str) -> bool {
    text.bytes()
        .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The test vectors of RFC 4648, section 10.
    const RFC4648: [(&str, &str, &str); 7] = [
        ("", "", ""),
        ("f", "Zg==", "66"),
        ("fo", "Zm8=", "666F"),
        ("foo", "Zm9v", "666F6F"),
        ("foob", "Zm9vYg==", "666F6F62"),
        ("fooba", "Zm9vYmE=", "666F6F6261"),
        ("foobar", "Zm9vYmFy", "666F6F626172"),
    ];

    #[test]
    fn lower_hex_is_its_sixteen_digits_alone() {
        assert!(is_lower_hex("0123456789abcdef"));
        assert!(is_lower_hex(""));
        for text in ["A", "g", "-", "0x1", " 1", "é"] {
            assert!(!is_lower_hex(text), "{text}");
        }
    }

    #[test]
    fn rfc_4648_s_examples_are_written_and_read() {
        for (bytes, base64, hex) in RFC4648 {
            assert_eq!(encode_base64(bytes.as_bytes()), base64);
            assert_eq!(decode_base64(base64).as_deref(), Some(bytes.as_bytes()));
            assert_eq!(encode_hex(bytes.as_bytes()), hex.to_ascii_lowercase());
            assert_eq!(decode_hex(hex).as_deref(), Some(bytes.as_bytes()));
            assert_eq!(
                decode_hex(&hex.to_ascii_lowercase()).as_deref(),
                Some(bytes.as_bytes())
            );
        }
    }

    #[test]
    fn base64_is_written_in_the_standard_alphabet() {
        assert_eq!(encode_base64(&[0xfb, 0xff]), "+/8=");
        assert_eq!(decode_base64("+/8="), Some(vec![0xfb, 0xff]));
    }

    #[test]
    fn base64_is_read_in_its_one_spelling() {
        for text in [
            "Zg",
            "Zg=",
            "Zg===",
            "Zh==",
            "-_8=",
            "Zm9v YmFy",
            "Zm9v\nYmFy",
            "Zg==Zg==",
            "Zm9vY",
            " Zm9v",
            "Zm9v=",
        ] {
            assert_eq!(decode_base64(text), None, "{text:?}");
        }
    }

    #[test]
    fn hex_is_read_as_pairs_of_digits_alone() {
        assert_eq!(decode_hex("aBcD"), Some(vec![0xab, 0xcd]));
        assert_eq!(decode_hex("00ff"), Some(vec![0x00, 0xff]));
        for text in ["abc", "zz", "66 6f", "0x66", "6g", " 66", "66\n"] {
            assert_eq!(decode_hex(text), None, "{text:?}");
        }
    }

    #[test]
    fn hex_is_written_in_lower_case() {
        assert_eq!(encode_hex(&[0xab, 0xcd, 0x00, 0x0f]), "abcd000f");
    }
}
