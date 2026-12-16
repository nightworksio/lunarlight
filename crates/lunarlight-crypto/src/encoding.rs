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

use base64::Engine;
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
    decoded(&STANDARD, text)
}

/// The bytes `text` writes in standard base64, written at the start of
/// `into`, and how many there are: what [`decode_base64`] reads, read as
/// strictly, without a byte allocated, for a caller that reads a DER block
/// or a key into a buffer of its own.
///
/// Nothing where `text` is not standard base64 as an encoder writes it, or
/// where its bytes do not fit in `into`. A buffer of exactly as many bytes
/// as `text` writes is enough. Where the answer is nothing, `into` may
/// hold part of the bytes, so it is read only up to the length answered.
///
/// ```
/// let mut der = [0_u8; 3];
/// assert_eq!(lunarlight_crypto::decode_base64_into("Zm9v", &mut der), Some(3));
/// assert_eq!(&der, b"foo");
/// assert_eq!(lunarlight_crypto::decode_base64_into("Zm9vYg==", &mut der), None);
/// ```
#[must_use]
pub fn decode_base64_into(text: &str, into: &mut [u8]) -> Option<usize> {
    decoded_into(&STANDARD, text, into)
}

/// The bytes `text` writes in `engine`'s alphabet, read into a buffer as
/// long as the most the text can write, then cut to what it wrote. Each
/// decoder that allocates reads through [`decoded_into`], so it and the one
/// that writes into the caller's buffer can never read a text two ways.
pub(crate) fn decoded(engine: &impl Engine, text: &str) -> Option<Vec<u8>> {
    let mut bytes = vec![0; base64::decoded_len_estimate(text.len())];
    let written = decoded_into(engine, text, &mut bytes)?;
    bytes.truncate(written);
    Some(bytes)
}

/// The bytes `text` writes in `engine`'s alphabet, written at the start of
/// `into`, and how many: nothing where the text is refused or they do not
/// fit. The engine checks the room it has as it writes each byte, so a
/// buffer of exactly the length is enough.
pub(crate) fn decoded_into(engine: &impl Engine, text: &str, into: &mut [u8]) -> Option<usize> {
    engine.decode_slice(text, into).ok()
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
/// as [`encode_hex`] writes them: `lunarlight-bytes`' test, handed on beside
/// the encoders it is the one spelling of.
pub use lunarlight_bytes::is_lower_hex;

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
    fn base64_is_read_into_a_buffer_of_exactly_its_length_and_no_shorter() {
        for (bytes, base64, _) in RFC4648 {
            let length = bytes.len();
            let mut exact = vec![0xaa; length];
            assert_eq!(decode_base64_into(base64, &mut exact), Some(length));
            assert_eq!(exact, bytes.as_bytes());
            let mut roomy = vec![0xaa; length + 2];
            assert_eq!(decode_base64_into(base64, &mut roomy), Some(length));
            assert_eq!(roomy.get(..length), Some(bytes.as_bytes()));
            assert_eq!(roomy.get(length..), Some(&[0xaa, 0xaa][..]));
            if let Some(short) = length.checked_sub(1) {
                let mut short = vec![0; short];
                assert_eq!(decode_base64_into(base64, &mut short), None, "{base64}");
            }
        }
    }

    #[test]
    fn base64_is_read_into_a_buffer_in_its_one_spelling_alone() {
        let mut room = [0; 16];
        for text in [
            "Zg",
            "Zg=",
            "Zh==",
            "-_8=",
            "Zm9v YmFy",
            "Zg==Zg==",
            "Zm9vé===",
        ] {
            assert_eq!(decode_base64_into(text, &mut room), None, "{text:?}");
            assert_eq!(decode_base64(text), None, "{text:?}");
        }
        assert_eq!(decode_base64_into("", &mut []), Some(0));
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
