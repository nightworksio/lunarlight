//! `Lunarlight\Crypto\Encoding`: bytes written as standard base64,
//! base64url and hexadecimal, and read back in the one spelling an encoder
//! writes, as every language reads them.

use ext_php_rs::binary::Binary;
use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;

use crate::thrown::made_by_factories;

/// Bytes written and read as a JWS, Web Authentication and a key's PEM
/// write them. Each reader takes a text in the one spelling an encoder
/// writes and refuses every other, so no value is taken under two: PHP's
/// own `base64_decode()` passes over what it does not read. What is written
/// or read may be a key, so each is a `SensitiveParameter`.
#[php_class]
#[php(name = "Lunarlight\\Crypto\\Encoding")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Encoding;

#[php_impl]
impl Encoding {
    /// `bytes` in standard base64, padded.
    #[php(sensitive(bytes))]
    pub fn base64(bytes: BinarySlice<u8>) -> String {
        lunarlight_encoding::encode_base64(bytes.into())
    }

    /// The bytes `text` writes in standard base64, padded, with no other
    /// character and no bit set past the last byte, or `null` where it is
    /// not written so.
    #[php(sensitive(text))]
    pub fn from_base64(text: BinarySlice<u8>) -> Option<Binary<u8>> {
        text_of(text)
            .and_then(lunarlight_encoding::decode_base64)
            .map(Binary::from)
    }

    /// `bytes` in base64url without padding, as a JWS writes them.
    #[php(name = "base64url", sensitive(bytes))]
    pub fn base64url(bytes: BinarySlice<u8>) -> String {
        lunarlight_encoding::encode_base64url(bytes.into())
    }

    /// The bytes `text` writes in base64url without padding, in the one
    /// spelling an encoder writes, or `null` where it is not written so.
    #[php(name = "fromBase64url", sensitive(text))]
    pub fn from_base64url(text: BinarySlice<u8>) -> Option<Binary<u8>> {
        text_of(text)
            .and_then(lunarlight_encoding::decode_base64url)
            .map(Binary::from)
    }

    /// `bytes` in lower-case hexadecimal.
    #[php(sensitive(bytes))]
    pub fn hex(bytes: BinarySlice<u8>) -> String {
        lunarlight_encoding::encode_hex(bytes.into())
    }

    /// The bytes `text` writes as an even number of hexadecimal digits in
    /// either case and nothing else, read in the same time whatever they
    /// are, or `null` where it is not.
    #[php(sensitive(text))]
    pub fn from_hex(text: BinarySlice<u8>) -> Option<Binary<u8>> {
        text_of(text)
            .and_then(lunarlight_encoding::decode_hex)
            .map(Binary::from)
    }

    /// Whether every character of `text` is a hexadecimal digit in lower
    /// case, an empty text among them.
    #[php(sensitive(text))]
    pub fn is_lower_hex(text: BinarySlice<u8>) -> bool {
        text_of(text).is_some_and(lunarlight_bytes::is_lower_hex)
    }
}

/// `text` as UTF-8, or nothing where it is not: bytes that are no text are
/// no spelling an encoder writes, so a reader answers them as it answers
/// any other it refuses, rather than with PHP's `TypeError`.
fn text_of(text: BinarySlice<'_, u8>) -> Option<&str> {
    std::str::from_utf8(text.into()).ok()
}
