//! `Lunarlight\Crypto\SharedKey`, the secret an HMAC is keyed with, and
//! `KeyError` and its `Reason`, why a key could not be read.

use ext_php_rs::binary::Binary;
use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::boxed::ZBox;
use ext_php_rs::exception::PhpException;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::ZendHashTable;

use super::Hash;
use crate::entries::invalid_argument_exception;
use crate::failure;
#[cfg(feature = "problem")]
use crate::problem::{Code, Explain, PhpInterfaceExplain, Problem, explained};
use crate::secret::Secret;
use crate::thrown::{Made, made_by_factories};

/// Why a key could not be read, by the name each has in every language.
/// An object PHP makes with no constructor holds the first, which PHP
/// never makes of a final class of an extension.
#[php_enum]
#[php(name = "Lunarlight\\Crypto\\Reason")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Reason {
    /// The text is not one PEM block with a label the reader takes.
    #[default]
    #[php(value = "armour")]
    Armour,
    /// The bytes are not DER of the structure the key is written in, or a
    /// member of a JWK is not base64url.
    #[php(value = "encoding")]
    Encoding,
    /// The text is not a JWK, or a JWK set: not a JSON object, or without
    /// a member its key type needs.
    #[php(value = "json")]
    Json,
    /// The key is of an algorithm, a curve or a type that is not read.
    #[php(value = "unsupported")]
    Unsupported,
    /// The key is written correctly and cannot be a key: a value of the
    /// wrong length, a zero modulus, an empty secret.
    #[php(value = "invalid")]
    Invalid,
    /// The text, a JWK set or the key in it is larger than is read.
    #[php(value = "too_large")]
    TooLarge,
}

/// A key that could not be read: why, and the name of the secret it was
/// read from, where it has one. It holds nothing of the key, so it may be
/// printed.
#[php_class]
#[php(name = "Lunarlight\\Crypto\\KeyError")]
#[php(extends(ce = invalid_argument_exception, stub = "\\InvalidArgumentException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
pub struct KeyError {
    reason: Reason,
    refusal: lunarlight_crypto::KeyError,
}

/// A key of no armour, which PHP never makes of a final class of an
/// extension with no constructor.
impl Default for KeyError {
    fn default() -> Self {
        Self {
            reason: Reason::default(),
            refusal: lunarlight_crypto::KeyError::from(lunarlight_crypto::Reason::Armour),
        }
    }
}

#[php_impl]
impl KeyError {
    /// Why the key could not be read.
    #[php(getter)]
    pub fn get_reason(&self) -> Reason {
        self.reason
    }

    /// The name of the secret the key was read from, or `null` where it
    /// has none. A name is never a part of the secret, so it is shown.
    #[php(getter)]
    pub fn get_name(&self) -> Option<String> {
        self.refusal.name().map(str::to_owned)
    }

    /// Why the key could not be read.
    pub fn reason(&self) -> Reason {
        self.reason
    }

    /// Why, in `snake_case`: the name of the reason, the same in every
    /// language.
    pub fn kind(&self) -> &'static str {
        self.reason.into()
    }
}

impl KeyError {
    /// The crate's refusal, to be thrown. One of a kind PHP has no case for
    /// yet is an `Error` that names it, which no build of the extension's
    /// own crate makes: it is made before it is known to be needed, as a
    /// closure for it would be code no refusal runs.
    pub(crate) fn thrown(error: lunarlight_crypto::KeyError) -> PhpException {
        let unknown = failure::uncased(error.kind());
        let made = Reason::try_from(error.kind()).ok().map(|reason| {
            let message = error.to_string();
            Made::new(
                Self {
                    reason,
                    refusal: error,
                },
                message,
            )
        });
        made.map_or(unknown, Made::thrown)
    }
}

/// A key that cannot be read turns into the problem its reader sees, under
/// the code the caller gives it, as the crate explains it.
#[cfg(feature = "problem")]
#[php_impl_interface]
impl Explain for KeyError {
    fn explain(&self, code: &Code) -> Problem {
        explained(&self.refusal, code)
    }
}

/// A secret both sides hold: what an HMAC is keyed with. It is held as the
/// crate holds it, in a secret no printer of PHP reaches: a dump shows its
/// redaction, it has no string, it cannot be serialised, and its bytes
/// leave only through `exposeBytes()`, which the caller writes.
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
    pub fn __construct(key: BinarySlice<u8>, name: Option<&str>) -> PhpResult<Self> {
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
    pub fn of(secret: &Secret) -> PhpResult<Self> {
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
        Binary::from(self.0.secret().expose().clone())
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

    /// What a dump shows of it: its name and its redaction.
    ///
    /// # Errors
    ///
    /// Memory for the array.
    pub fn __debug_info(&self) -> PhpResult<ZBox<ZendHashTable>> {
        let mut shown = ZendHashTable::new();
        shown.insert("name", self.get_name())?;
        shown.insert("key", self.redacted())?;
        Ok(shown)
    }
}

impl SharedKey {
    /// The key `secret` holds.
    ///
    /// # Errors
    ///
    /// A `KeyError` where it is empty.
    fn made(secret: lunarlight_secret::Secret<Vec<u8>>) -> PhpResult<Self> {
        lunarlight_crypto::SharedKey::new(secret)
            .map(Self)
            .map_err(KeyError::thrown)
    }
}
