//! `Lunarlight\Crypto\SharedKey`, the secret an HMAC is keyed with, a
//! value is sealed under and a body is coded under.

use ext_php_rs::binary::Binary;
use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};
use lunarlight_crypto_native::AwsLc;
use lunarlight_crypto_rustcrypto::RustCrypto;
use zeroize::Zeroize;

use super::drawn::drawing;
use super::{Coding, CryptoError, Hash, KeyError, Sealing};
use crate::secret::Secret;

/// A secret both sides hold: what an HMAC is keyed with, a value is sealed
/// under and a body is coded under. It is held as the crate holds it, in a
/// secret no printer of PHP reaches: a dump shows its redaction, it has no
/// string, it cannot be serialised, and its bytes leave only through
/// `exposeBytes()`, which the caller writes.
#[php_class]
#[php(name = "Lunarlight\\Crypto\\SharedKey")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct SharedKey(pub(crate) lunarlight_crypto::SharedKey);

#[php_impl]
impl SharedKey {
    /// The key whose bytes are `key`, named `name` where its configuration
    /// gives it one, which is shown wherever the key would be.
    ///
    /// # Errors
    ///
    /// A `KeyError` of `Reason::Invalid` where `key` is empty: an HMAC under
    /// no key is one anybody can make.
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
    /// A `KeyError` of `Reason::Invalid` where the secret is empty.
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

    /// The key's bytes, for the code that signs with them and nothing
    /// else: whatever is done with what it answers, writing it to a log
    /// included, is done by a caller that wrote `expose`.
    pub fn expose_bytes(&self) -> Binary<u8> {
        exposed(self.0.secret())
    }

    /// The HMAC of `message` under the key, over `hash`: as many bytes as
    /// the hash's digest. An HMAC over SHA-1 is for the senders that still
    /// sign with it; what is new is signed over SHA-256 or longer.
    #[php(sensitive(message))]
    pub fn hmac(&self, hash: Hash, message: BinarySlice<u8>) -> Binary<u8> {
        Binary::from(lunarlight_crypto::hmac(
            &self.0,
            hash.read(),
            message.into(),
        ))
    }

    /// Whether `tag` is the HMAC of `message` under the key over `hash`,
    /// compared in time that says nothing of where the two differ. A tag of
    /// another length is not the HMAC.
    #[php(sensitive(message, tag))]
    pub fn hmac_holds(&self, hash: Hash, message: BinarySlice<u8>, tag: BinarySlice<u8>) -> bool {
        lunarlight_crypto::hmac_holds(&self.0, hash.read(), message.into(), tag.into())
    }

    /// `plain` sealed under the key as `sealing` says: a salt and a nonce
    /// drawn for it from `random`, a `Random\Randomizer`, PHP's own where it
    /// is left out, then the ciphertext and the tag, under the key
    /// HKDF-SHA256 derives with that salt for the sealing's purpose and
    /// cipher, bound to its data. A value kept so carries its own salt and
    /// nonce, is sealed under a key of its own, and opens with `open()` in
    /// every language.
    ///
    /// # Errors
    ///
    /// A `CryptoError` of `Failure::Unsealable` where the randomizer gives
    /// no bytes, with what it threw before it, and a `TypeError` for a
    /// randomizer of another type.
    #[php(sensitive(plain))]
    pub fn seal(
        &self,
        sealing: &Sealing,
        plain: BinarySlice<u8>,
        random: Option<&Zval>,
    ) -> Result<Binary<u8>, PhpException> {
        let plain = <&[u8]>::from(plain);
        drawing(random, |drawn| {
            AwsLc::new(drawn).sealed(&self.0, sealing.read(), plain)
        })
        .map(Binary::from)
    }

    /// What `sealed` holds, sealed under the key as `sealing` says, as a
    /// secret with no name: what is sealed is most often a credential.
    ///
    /// # Errors
    ///
    /// A `CryptoError` of `Failure::Unsealed` where it was sealed under
    /// another key, for another purpose, bound to other data, with another
    /// cipher, or changed since.
    #[php(sensitive(sealed))]
    pub fn open(&self, sealing: &Sealing, sealed: BinarySlice<u8>) -> Result<Secret, PhpException> {
        AwsLc::verifying()
            .opened(&self.0, sealing.read(), sealed.into())
            .map(Secret)
            .map_err(|error| CryptoError::thrown(error, None))
    }

    /// What `sealed` holds, sealed under the key as `sealing` says in the
    /// earlier form, which has no salt and which `seal()` does not write, as
    /// a secret with no name. `open()` opens none of it: it is asked for by
    /// name where a store holds such values, each sealed anew with `seal()`
    /// when next it is written. A build that reads the earlier form alone
    /// opens nothing `seal()` wrote, so going back to one costs what was
    /// written since.
    ///
    /// # Errors
    ///
    /// As `open()`, which tells no reason from another, and for a value
    /// `seal()` wrote.
    #[php(sensitive(sealed))]
    pub fn open_earlier(
        &self,
        sealing: &Sealing,
        sealed: BinarySlice<u8>,
    ) -> Result<Secret, PhpException> {
        AwsLc::verifying()
            .opened_earlier(&self.0, sealing.read(), sealed.into())
            .map(Secret)
            .map_err(|error| CryptoError::thrown(error, None))
    }

    /// `plain` coded under the key, the keying material, in RFC 8188's
    /// `aes128gcm` as `coding` says, with a salt drawn for it from
    /// `random`, a `Random\Randomizer`, PHP's own where it is left out.
    ///
    /// # Errors
    ///
    /// A `CryptoError` of `Failure::Uncodable` for a record size below
    /// `Coding::FEWEST_RECORD_BYTES` or past four bytes, or a key id past
    /// 255 bytes, asked before anything is drawn; one of
    /// `Failure::Unsealable` where the randomizer gives no bytes; and a
    /// `TypeError` for a randomizer of another type.
    #[php(sensitive(plain))]
    pub fn seal_coded(
        &self,
        coding: &Coding,
        plain: BinarySlice<u8>,
        random: Option<&Zval>,
    ) -> Result<Binary<u8>, PhpException> {
        let plain = <&[u8]>::from(plain);
        drawing(random, |drawn| {
            let coding = coding
                .read()
                .ok_or(lunarlight_crypto::CryptoError::Uncodable)?;
            RustCrypto::new(drawn).sealed_coded(&self.0, coding, plain)
        })
        .map(Binary::from)
    }

    /// What the coded body `sealed` holds under the key, as a secret with
    /// no name.
    ///
    /// # Errors
    ///
    /// A `CryptoError` of `Failure::Unsealed` where it was coded under
    /// other keying material, changed since, cut short, or is not a coded
    /// body.
    #[php(sensitive(sealed))]
    pub fn open_coded(&self, sealed: BinarySlice<u8>) -> Result<Secret, PhpException> {
        RustCrypto::verifying()
            .opened_coded(&self.0, sealed.into())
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

/// What a dump shows of a key held in `secret`: the name of the secret it
/// was read from, and its redaction, which says nothing of its bytes.
///
/// # Errors
///
/// Memory for the array.
pub(super) fn dumped<T: Zeroize>(
    secret: &lunarlight_secret::Secret<T>,
) -> Result<ZBox<ZendHashTable>, PhpException> {
    let mut shown = ZendHashTable::new();
    shown.insert("name", secret.name())?;
    shown.insert("key", secret.redacted())?;
    Ok(shown)
}

/// `secret` as a secret of text, named after it, for a reader of text, a
/// PEM block, a JWK or base64url: bytes that are no text are read as
/// characters that are none, which each reader refuses as it refuses any.
pub(crate) fn text(secret: &Secret) -> lunarlight_secret::Secret<String> {
    let text = String::from_utf8_lossy(secret.0.expose()).into_owned();
    secret.0.derived(text)
}

/// The bytes of a key held in `secret`, for the method whose name starts
/// with `expose` and nothing else.
pub(super) fn exposed<T: AsRef<[u8]> + Zeroize>(
    secret: &lunarlight_secret::Secret<T>,
) -> Binary<u8> {
    Binary::from(secret.expose().as_ref().to_vec())
}

impl SharedKey {
    /// The key `secret` holds.
    ///
    /// # Errors
    ///
    /// A `KeyError` where it is empty.
    fn made(secret: lunarlight_secret::Secret<Vec<u8>>) -> Result<Self, PhpException> {
        lunarlight_crypto::SharedKey::new(secret)
            .map(Self)
            .map_err(KeyError::thrown)
    }
}
