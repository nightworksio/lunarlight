//! `Lunarlight\Crypto\BoxPublicKey` and `BoxPrivateKey`, the X25519
//! halves of libsodium's sealed box, which seals a value for whoever holds
//! the private half.
//!
//! A sealed box is for a recipient alone, from a sender who keeps nothing
//! that opens it: each value is sealed under a key pair drawn for it alone,
//! whose private half is forgotten at once. Every implementation writes the
//! bytes libsodium's `crypto_box_seal` writes, so libsodium opens what this
//! seals, and this opens what libsodium seals. Unlike a value a `SharedKey`
//! seals, a box is bound to no purpose and proves nothing of who sealed it.

use ext_php_rs::binary::Binary;
use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};
use lunarlight_crypto::{BOX_KEY_LENGTH, BOX_SEAL_BYTES};
use lunarlight_crypto_rustcrypto::RustCrypto;

use super::drawn::drawing;
use super::key::{dumped, exposed};
use super::{CryptoError, KeyError};
use crate::secret::Secret;

/// The public half of a sealed box's key pair: what is published so that
/// others can seal values for it. It is no secret, so its bytes are
/// shown.
#[php_class]
#[php(name = "Lunarlight\\Crypto\\BoxPublicKey")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct BoxPublicKey(lunarlight_crypto::BoxPublicKey);

#[php_impl]
impl BoxPublicKey {
    /// How many bytes a key is.
    const LENGTH: usize = BOX_KEY_LENGTH;
    /// How many bytes a box is longer than the value it holds: the public
    /// half of its own key pair and the tag.
    const SEAL_BYTES: usize = BOX_SEAL_BYTES;

    /// The key whose 32 bytes are `bytes`.
    ///
    /// # Errors
    ///
    /// A `KeyError` of `Reason::Invalid` where they are not 32 bytes.
    #[php(sensitive(bytes))]
    pub fn __construct(bytes: BinarySlice<u8>) -> Result<Self, PhpException> {
        lunarlight_crypto::BoxPublicKey::new(bytes.into())
            .map(Self)
            .map_err(KeyError::thrown)
    }

    /// The key's 32 bytes.
    pub fn bytes(&self) -> Binary<u8> {
        Binary::from(self.0.as_bytes().to_vec())
    }

    /// `plain` sealed in a box only the private half opens: the public half
    /// of a key pair whose private half is drawn for it from `random`, a
    /// `Random\Randomizer`, PHP's own where it is left out, then the tag
    /// and the ciphertext, `SEAL_BYTES` longer than `plain`.
    ///
    /// # Errors
    ///
    /// A `CryptoError` of `Failure::Refused` where the key is a point of
    /// small order, whose secret with any key is known to all, as
    /// libsodium refuses it; one of `Failure::Unsealable` where the
    /// randomizer gives no bytes; and a `TypeError` for a randomizer of
    /// another type.
    #[php(sensitive(plain))]
    pub fn seal(
        &self,
        plain: BinarySlice<u8>,
        random: Option<&Zval>,
    ) -> Result<Binary<u8>, PhpException> {
        let plain = <&[u8]>::from(plain);
        drawing(random, |drawn| {
            RustCrypto::new(drawn).sealed_box(&self.0, plain)
        })
        .map(Binary::from)
    }
}

/// The private half of a sealed box's key pair, which opens what is sealed
/// for its public half. It is held as the crate holds it, in a secret no
/// printer of PHP reaches: a dump shows its name and its redaction, it has
/// no string, it cannot be serialised, and its bytes leave only through
/// `exposeBytes()`.
#[php_class]
#[php(name = "Lunarlight\\Crypto\\BoxPrivateKey")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct BoxPrivateKey(lunarlight_crypto::BoxPrivateKey);

#[php_impl]
impl BoxPrivateKey {
    /// How many bytes a key is.
    const LENGTH: usize = BOX_KEY_LENGTH;

    /// The key whose 32 bytes are `key`, named `name` where its
    /// configuration gives it one, which is shown wherever the key would
    /// be.
    ///
    /// # Errors
    ///
    /// A `KeyError` of `Reason::Invalid` where they are not 32 bytes.
    #[php(sensitive(key))]
    pub fn __construct(key: BinarySlice<u8>, name: Option<&str>) -> Result<Self, PhpException> {
        Self::made(&lunarlight_secret::Secret::named_if(
            name,
            <&[u8]>::from(key).to_vec(),
        ))
    }

    /// The key whose bytes are `secret`'s, named after it.
    ///
    /// # Errors
    ///
    /// A `KeyError` of `Reason::Invalid` where they are not 32 bytes.
    #[php(sensitive(secret))]
    pub fn of(secret: &Secret) -> Result<Self, PhpException> {
        Self::made(&secret.0)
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

    /// The key's bytes, for the code that opens with them and nothing
    /// else: whatever is done with what it answers is done by a caller that
    /// wrote `expose`.
    pub fn expose_bytes(&self) -> Binary<u8> {
        exposed(self.0.secret())
    }

    /// The public half: what is published so that others can seal values
    /// for it.
    pub fn public(&self) -> BoxPublicKey {
        BoxPublicKey(RustCrypto::verifying().box_public_half(&self.0))
    }

    /// What the box `sealed` holds, as a secret with no name: what is
    /// sealed is most often a credential.
    ///
    /// # Errors
    ///
    /// A `CryptoError` of `Failure::Unsealed` where it was sealed for
    /// another key, is shorter than a box, or was changed since.
    #[php(sensitive(sealed))]
    pub fn open(&self, sealed: BinarySlice<u8>) -> Result<Secret, PhpException> {
        RustCrypto::verifying()
            .opened_box(&self.0, sealed.into())
            .map(Secret)
            .map_err(|error| CryptoError::thrown(error, None))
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

impl BoxPrivateKey {
    /// The key `secret` holds, which the crate copies.
    ///
    /// # Errors
    ///
    /// A `KeyError` where it is not 32 bytes.
    fn made(secret: &lunarlight_secret::Secret<Vec<u8>>) -> Result<Self, PhpException> {
        lunarlight_crypto::BoxPrivateKey::new(secret)
            .map(Self)
            .map_err(KeyError::thrown)
    }
}
