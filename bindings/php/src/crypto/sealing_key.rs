//! `Lunarlight\Crypto\SealingKey`, a 32-byte key of the caller's that
//! values are sealed under, in the crate's form, whose first byte is its
//! version.
//!
//! It seals with aws-lc, through the crate's own steps, which answer at
//! once.

use ext_php_rs::binary::Binary;
use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};
use lunarlight_crypto::{SEALING_KEY_LENGTH, SEALING_KEY_VERSION};
use lunarlight_crypto_native::AwsLc;

use super::KeyError;
use super::drawn::drawing;
use super::jws::at_once;
use super::key::dumped;
use crate::secret::Secret;

/// A key of the caller's own, 32 bytes drawn at random, that seals values
/// with associated data. It is held as the crate holds it, in a secret no
/// printer of PHP reaches: a dump shows its redaction, it has no string,
/// it cannot be serialised, and its bytes leave only through
/// `exposeBytes()`.
#[php_class]
#[php(name = "Lunarlight\\Crypto\\SealingKey")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct SealingKey(lunarlight_crypto::SealingKey);

#[php_impl]
impl SealingKey {
    /// The bytes of a key.
    const LENGTH: usize = SEALING_KEY_LENGTH;
    /// The version of the form, the first byte of what is sealed.
    const VERSION: u8 = SEALING_KEY_VERSION;

    /// The key whose bytes are `key`, named `name` where its configuration
    /// gives it one, which is shown wherever the key would be.
    ///
    /// # Errors
    ///
    /// A `KeyError` of `Reason::Invalid` where `key` is not 32 bytes.
    #[php(sensitive(key))]
    pub fn __construct(key: BinarySlice<u8>, name: Option<&str>) -> Result<Self, PhpException> {
        Self::made(lunarlight_secret::Secret::named_if(
            name,
            <&[u8]>::from(key),
        ))
    }

    /// The key whose bytes are `secret`'s, named after it.
    ///
    /// # Errors
    ///
    /// A `KeyError` of `Reason::Invalid` where it is not 32 bytes.
    #[php(sensitive(secret))]
    pub fn of(secret: &Secret) -> Result<Self, PhpException> {
        Self::made(secret.0.clone())
    }

    /// The name of the secret the key was read from, or `null` where it
    /// has none.
    #[php(getter)]
    pub fn get_name(&self) -> Option<String> {
        self.0.name().map(str::to_owned)
    }

    /// How it is shown wherever its bytes would be: `[REDACTED:NAME]`, or
    /// `[REDACTED]` where it has no name.
    pub fn redacted(&self) -> String {
        self.0.secret().redacted()
    }

    /// The key's bytes, for the code that seals with them and nothing
    /// else.
    pub fn expose_bytes(&self) -> Binary<u8> {
        Binary::from(self.0.secret().expose().clone())
    }

    /// `plain` sealed under the key and bound to `bound`, data that is not
    /// in what is sealed and without which it does not open, with a salt
    /// and a nonce drawn for it from `random`, a `Random\Randomizer`, PHP's
    /// own where it is left out.
    ///
    /// # Errors
    ///
    /// A `CryptoError` of `Failure::Unsealable` where the randomizer gives
    /// no bytes, with what it threw before it, and a `TypeError` for a
    /// randomizer of another type.
    #[php(sensitive(plain))]
    pub fn seal(
        &self,
        bound: BinarySlice<u8>,
        plain: BinarySlice<u8>,
        random: Option<&Zval>,
    ) -> Result<Binary<u8>, PhpException> {
        let (bound, plain) = (<&[u8]>::from(bound), <&[u8]>::from(plain));
        drawing(random, |drawn| {
            let waiting = lunarlight_crypto::CryptoError::Unsealable { name: None };
            at_once(self.0.seal(&AwsLc::new(drawn), bound, plain), waiting)
        })
        .map(Binary::from)
    }

    /// What `sealed` holds, sealed under the key and bound to `bound`, as
    /// a secret with no name.
    ///
    /// # Errors
    ///
    /// A `CryptoError` of `Failure::Unsealed` where it is of another
    /// version, was sealed under another key or bound to other data, or was
    /// changed since.
    #[php(sensitive(sealed))]
    pub fn open(
        &self,
        bound: BinarySlice<u8>,
        sealed: BinarySlice<u8>,
    ) -> Result<Secret, PhpException> {
        drawing(None, |drawn| {
            let waiting = lunarlight_crypto::CryptoError::Unsealed { name: None };
            at_once(
                self.0.open(&AwsLc::new(drawn), bound.into(), sealed.into()),
                waiting,
            )
        })
        .map(Secret)
    }

    /// What a dump shows of it: its name and its redaction.
    ///
    /// # Errors
    ///
    /// Memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        dumped(self.0.secret())
    }
}

impl SealingKey {
    /// The key `secret` holds.
    ///
    /// # Errors
    ///
    /// A `KeyError` where it is not 32 bytes.
    fn made(secret: lunarlight_secret::Secret<Vec<u8>>) -> Result<Self, PhpException> {
        lunarlight_crypto::SealingKey::new(secret)
            .map(Self)
            .map_err(KeyError::thrown)
    }
}
