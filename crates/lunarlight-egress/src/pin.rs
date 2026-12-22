//! What a certificate is recognised by where no authority signed it.

use std::fmt;

use lunarlight_encoding::{decode_hex_lower, encode_hex};

/// The SHA-256 of a certificate: of the end-entity certificate's DER
/// encoding, whole.
///
/// A certificate made for one service inside a stack is signed by no
/// authority, so it is judged by this alone. It is written as 64 lower-case
/// hexadecimal digits, one spelling so that two lists of pins compare as
/// text. It identifies a certificate and is no secret.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Pin([u8; 32]);

impl Pin {
    /// The pin whose SHA-256 is `digest`, for the adapter that hashes the
    /// certificate it was shown.
    #[must_use]
    pub const fn new(digest: [u8; 32]) -> Self {
        Self(digest)
    }

    /// The SHA-256 it is, for the adapter that compares it with the one of
    /// the certificate it was shown.
    #[must_use]
    pub const fn digest(&self) -> [u8; 32] {
        self.0
    }

    /// The pin `text` writes, or nothing where it writes none.
    ///
    /// Read here and not compared as text at the handshake, so a pin that is
    /// misspelt is found where it is configured rather than as a service
    /// that cannot be reached.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        // Lower case alone, so a pin has the one spelling; any length but
        // that of 32 bytes is no SHA-256.
        let digest = decode_hex_lower(text)?;
        digest.try_into().ok().map(Self)
    }
}

/// As it is configured, and as [`Pin::parse`] reads it.
impl fmt::Display for Pin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&encode_hex(&self.0))
    }
}

impl fmt::Debug for Pin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Pin({self})")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pin_is_written_as_it_is_read() {
        let text = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        let pin = Pin::parse(text).unwrap();
        assert_eq!(pin.to_string(), text);
        assert_eq!(format!("{pin:?}"), format!("Pin({text})"));
        assert_eq!(Pin::parse(&"0".repeat(64)), Some(Pin::new([0; 32])));
        assert_eq!(Pin::parse(&"1f".repeat(32)), Some(Pin::new([0x1f; 32])));
        assert_eq!(Pin::new([0x1f; 32]).digest(), [0x1f; 32]);
    }

    #[test]
    fn what_is_not_64_lower_case_digits_is_no_pin() {
        for text in [
            String::new(),
            "a".repeat(63),
            "a".repeat(65),
            "A".repeat(64),
            "g".repeat(64),
            "ab:".repeat(21),
        ] {
            assert_eq!(Pin::parse(&text), None, "{text}");
        }
    }
}
