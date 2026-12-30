//! `Lunarlight\Crypto\KeyError` and its `Reason`, why a key could not be
//! read, and `CryptoError` and its `Failure`, why what was asked of a key
//! could not be done. Neither holds anything of the key, so both may be
//! printed: each names the secret the key was read from, where it has one.

use ext_php_rs::exception::PhpException;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::Zval;
use lunarlight_said::Says as _;

use crate::entries::{invalid_argument_exception, runtime_exception};
use crate::failure;
#[cfg(feature = "problem")]
use crate::problem::{Code, Explain, PhpInterfaceExplain, Problem, explained};
use crate::thrown::{Made, thrown_by_factories};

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
#[cfg_attr(
    feature = "problem",
    php(implements(crate::problem::PhpInterfaceRefusal))
)]
#[php(name = "Lunarlight\\Crypto\\KeyError")]
#[php(extends(ce = invalid_argument_exception, stub = "\\InvalidArgumentException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = thrown_by_factories)]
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
    /// The crate's refusal, to be thrown. One of a kind PHP has no case for yet
    /// is an `Error` that names it, which no build of the extension's own crate
    /// makes.
    pub(crate) fn thrown(error: lunarlight_crypto::KeyError) -> PhpException {
        let unknown = error.kind();
        let made = Reason::try_from(error.kind()).ok().map(|reason| {
            let message = error.to_string();
            Made {
                said: Some(error.said().into_owned()),
                ..Made::new(
                    Self {
                        reason,
                        refusal: error,
                    },
                    message,
                )
            }
        });
        made.map(Made::thrown)
            .ok_or(unknown)
            .unwrap_or_else(failure::uncased)
    }
}

/// A key that cannot be read turns into the problem its reader sees, under
/// the code the caller gives it, as the crate explains it.
#[cfg(feature = "problem")]
#[php_impl_interface]
impl Explain for KeyError {
    fn explain(&self, code: &Code) -> Result<Problem, PhpException> {
        Ok(explained(&self.refusal, code))
    }
}

/// Why what was asked of a key could not be done, by the name each has in
/// every language. An object PHP makes with no constructor holds the
/// first, which PHP never makes of a final class of an extension.
#[php_enum]
#[php(name = "Lunarlight\\Crypto\\Failure")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Failure {
    /// The key is of the right kind, and is refused: a point off its curve,
    /// a scalar that is zero or not below its order, or a point of small
    /// order, whose secret with any key is known to all.
    #[default]
    #[php(value = "refused")]
    Refused,
    /// Nothing can be sealed here: the source of random bytes gave none.
    #[php(value = "unsealable")]
    Unsealable,
    /// What was sealed cannot be opened: it was sealed under another key,
    /// for another purpose, bound to other data or with another cipher, or
    /// changed since.
    #[php(value = "unsealed")]
    Unsealed,
    /// The value is longer than the form it is sealed in holds.
    #[php(value = "too_long")]
    TooLong,
    /// The coding asked for cannot be written: records of fewer than 18
    /// bytes, or a key id longer than the 255 bytes the one byte of its
    /// length counts. It says nothing of the key or the host, so it is told
    /// apart from a host that cannot seal.
    #[php(value = "uncodable")]
    Uncodable,
    /// The key is not of the kind the algorithm takes: a shared secret for
    /// a signature of a private key, or a key on another curve.
    #[php(value = "wrong_key")]
    WrongKey,
    /// No signature of the algorithm is made or checked here: RSA over
    /// SHA-1 and ML-DSA are checked and never made.
    #[php(value = "unsupported")]
    Unsupported,
    /// No public half of a key of its kind is given here. It names the
    /// kind, where `Refused` is a key of a kind that is taken and refused,
    /// so that a caller knows to give another kind of key.
    #[php(value = "unsupported_key")]
    UnsupportedKey,
    /// The key could not be read from the secret it was handed in, as the
    /// `KeyError` it holds says.
    #[php(value = "unread")]
    Unread,
}

#[cfg(any(feature = "oauth", feature = "webpush"))]
impl Failure {
    /// The case of what `error` says could not be done, where PHP has one:
    /// a component's refusal that holds what its signer or sealer refused
    /// answers its failure by it.
    pub(crate) fn of(error: &lunarlight_crypto::CryptoError) -> Option<Self> {
        Self::try_from(error.kind()).ok()
    }
}

/// Why what was asked of a key could not be done: the failure, and the
/// name of the secret the key was read from, where it has one. It holds
/// nothing of the key or of what was sealed, so it may be printed. Where
/// the source of random bytes threw, what it threw is the throwable
/// before it.
#[php_class]
#[cfg_attr(
    feature = "problem",
    php(implements(crate::problem::PhpInterfaceRefusal))
)]
#[php(name = "Lunarlight\\Crypto\\CryptoError")]
#[php(extends(ce = runtime_exception, stub = "\\RuntimeException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = thrown_by_factories)]
pub struct CryptoError {
    failure: Failure,
    refusal: lunarlight_crypto::CryptoError,
}

/// A key refused, which PHP never makes of a final class of an extension
/// with no constructor.
impl Default for CryptoError {
    fn default() -> Self {
        Self {
            failure: Failure::default(),
            refusal: lunarlight_crypto::CryptoError::Refused { name: None },
        }
    }
}

#[php_impl]
impl CryptoError {
    /// Why it could not be done.
    #[php(getter)]
    pub fn get_reason(&self) -> Failure {
        self.failure
    }

    /// The name of the secret the key was read from, or `null` where it
    /// has none, or the failure is of no key. A name is never a part of
    /// the secret, so it is shown.
    #[php(getter)]
    pub fn get_name(&self) -> Option<String> {
        use lunarlight_crypto::CryptoError::{
            Refused, Unread, Unsealable, Unsealed, UnsupportedKey, WrongKey,
        };
        match &self.refusal {
            Refused { name }
            | Unsealable { name }
            | Unsealed { name }
            | WrongKey { name, .. }
            | UnsupportedKey { name, .. } => name.clone(),
            Unread(error) => error.name().map(str::to_owned),
            _ => None,
        }
    }

    /// Why it could not be done.
    pub fn reason(&self) -> Failure {
        self.failure
    }

    /// Why, in `snake_case`: the name of the failure, the same in every
    /// language.
    pub fn kind(&self) -> &'static str {
        self.failure.into()
    }
}

impl CryptoError {
    /// The crate's refusal, to be thrown, with `previous` before it: what the
    /// source of random bytes threw. One of a kind PHP has no case for yet is
    /// an `Error` that names it, which nothing PHP reaches makes.
    pub(crate) fn thrown(
        error: lunarlight_crypto::CryptoError,
        previous: Option<Zval>,
    ) -> PhpException {
        let unknown = error.kind();
        let made = Failure::try_from(error.kind()).ok().map(|failure| {
            let message = error.to_string();
            Made {
                said: Some(error.said().into_owned()),
                fields: Self {
                    failure,
                    refusal: error,
                },
                message,
                previous,
            }
        });
        made.map(Made::thrown)
            .ok_or(unknown)
            .unwrap_or_else(failure::uncased)
    }
}

/// What could not be done with a key turns into the problem its caller
/// sees, under the code the caller gives it, as the crate explains it.
#[cfg(feature = "problem")]
#[php_impl_interface]
impl Explain for CryptoError {
    fn explain(&self, code: &Code) -> Result<Problem, PhpException> {
        Ok(explained(&self.refusal, code))
    }
}
