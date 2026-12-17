//! `Lunarlight\Http\IdempotencyKey`: the name of one attempt at a change,
//! which a request carries so that a service carries out a request it
//! receives twice once.

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;

use super::refusal::Refusal as _;
use super::{Headers, IdempotencyKeyError, text_from};
use crate::failure;
use crate::thrown::made_by_factories;

/// An idempotency key: printable ASCII and spaces, at most 255 bytes. It
/// names an attempt and authorises nothing, so it is shown. Only the
/// extension makes one.
#[php_class]
#[php(name = "Lunarlight\\Http\\IdempotencyKey")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct IdempotencyKey(pub(crate) Option<lunarlight_http::IdempotencyKey>);

#[php_impl]
impl IdempotencyKey {
    /// The header a key is carried in.
    const HEADER: &str = lunarlight_http::idempotency::HEADER;

    /// The most bytes of a key.
    const MOST_BYTES: i64 = 255;

    /// `key`, where it is one.
    ///
    /// # Errors
    ///
    /// An `IdempotencyKeyError` of `empty`, `too_long` or `character`, at
    /// the byte of the fault.
    #[php(sensitive(key))]
    pub fn of(key: &str) -> Result<Self, PhpException> {
        lunarlight_http::IdempotencyKey::new(key)
            .map(|key| Self(Some(key)))
            .map_err(IdempotencyKeyError::thrown)
    }

    /// The key sixteen drawn bytes make, written as a UUID of version 4,
    /// such as `random_bytes(16)` draws.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `bytes` is not sixteen bytes.
    pub fn from_random(bytes: BinarySlice<u8>) -> Result<Self, PhpException> {
        let bytes = <[u8; 16]>::try_from(<&[u8]>::from(bytes))
            .map_err(|_| failure::value_error("a key is made of sixteen bytes"))?;
        Ok(Self(Some(lunarlight_http::IdempotencyKey::from_random(
            bytes,
        ))))
    }

    /// The key a service reads from `headers`, bare or quoted, or `null`
    /// where it reads none.
    pub fn read(headers: &Headers) -> Option<Self> {
        lunarlight_http::IdempotencyKey::read(&headers.0).map(|key| Self(Some(key)))
    }

    /// The key.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made it with no constructor, which it never
    /// does.
    #[php(getter)]
    pub fn get_key(&self) -> Result<String, PhpException> {
        text_from(self.0.as_ref(), lunarlight_http::IdempotencyKey::as_str)
    }
}
