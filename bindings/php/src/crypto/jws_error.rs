//! `Lunarlight\Crypto\JwsError` and its `JwsReason`: why a token is refused
//! before or while its signature is checked. It names what is wrong and
//! never a part of the token, so it may be printed.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use lunarlight_crypto::jws;

use super::ChainReason;
use crate::entries::runtime_exception;
use crate::failure;
#[cfg(feature = "problem")]
use crate::problem::{Code, Explain, PhpInterfaceExplain, Problem, explained};
use crate::thrown::{Made, thrown_by_factories};

/// Why a token is refused, by the name each has in every language, in the
/// order they are asked. An object PHP makes with no constructor holds the
/// first, which PHP never makes of a final class of an extension.
#[php_enum]
#[php(name = "Lunarlight\\Crypto\\JwsReason")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum JwsReason {
    /// The token is not in its form: longer than is read, not three
    /// parts, a part that is not base64url, a header that is not a JSON
    /// object or whose `kid` is not text; or, once its key is found, a
    /// signature longer than any algorithm makes.
    #[default]
    #[php(value = "malformed")]
    Malformed,
    /// The header names an algorithm that is not accepted, or none.
    #[php(value = "algorithm")]
    Algorithm,
    /// The header marks a member as critical, with `crit`: it asks for an
    /// extension that is not understood here.
    #[php(value = "critical")]
    Critical,
    /// The header names a key the set does not hold, or names none where
    /// the set holds more than one.
    #[php(value = "unknown_key")]
    UnknownKey,
    /// The key that was found is not one for the algorithm: of another
    /// kind, or its `alg` or its `use` says it is for something else.
    #[php(value = "unfit_key")]
    UnfitKey,
    /// The key that was named cannot be used: the set passed it over, or
    /// it or the algorithm is refused where the signature is checked.
    #[php(value = "unusable_key")]
    UnusableKey,
    /// The signature is not the key's signature of what the token signs.
    #[php(value = "wrong_signature")]
    WrongSignature,
    /// The certificates the token carries do not vouch for its key, as
    /// the error's `chain()` says; its `kind()` is the chain's.
    #[php(value = "chain")]
    Chain,
}

/// A token that was refused: why. Only the extension makes one. Where the
/// extension carries `problem`, it explains itself as the problem its
/// caller sees.
#[php_class]
#[cfg_attr(
    feature = "problem",
    php(implements(crate::problem::PhpInterfaceRefusal))
)]
#[php(name = "Lunarlight\\Crypto\\JwsError")]
#[php(extends(ce = runtime_exception, stub = "\\RuntimeException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = thrown_by_factories)]
pub struct JwsError {
    reason: JwsReason,
    refusal: jws::JwsError,
}

/// A token not in its form, which PHP never makes of a final class of an
/// extension with no constructor.
impl Default for JwsError {
    fn default() -> Self {
        Self {
            reason: JwsReason::default(),
            refusal: jws::JwsError::Malformed,
        }
    }
}

#[php_impl]
impl JwsError {
    /// Why the token was refused.
    #[php(getter)]
    pub fn get_reason(&self) -> JwsReason {
        self.reason
    }

    /// Why the token was refused.
    pub fn reason(&self) -> JwsReason {
        self.reason
    }

    /// Why, in `snake_case`: the name of the reason, the same in every
    /// language, and where the certificates do not vouch for the key, the
    /// name of the chain's reason.
    pub fn kind(&self) -> &'static str {
        self.refusal.kind()
    }

    /// Why the certificates the token carries do not vouch for its key, or
    /// `null` where it was refused for another reason.
    pub fn chain(&self) -> Option<ChainReason> {
        match self.refusal {
            jws::JwsError::Chain(chain) => ChainReason::try_from(chain.kind()).ok(),
            _ => None,
        }
    }
}

impl JwsError {
    /// The crate's refusal, to be thrown. One of a kind PHP has no case for yet
    /// is an `Error` that names it, which no build of the extension's own crate
    /// makes.
    pub(crate) fn thrown(error: jws::JwsError) -> ext_php_rs::exception::PhpException {
        let unknown = error.kind();
        let reason = match error {
            jws::JwsError::Chain(chain) => {
                ChainReason::try_from(chain.kind()).map(|_| JwsReason::Chain)
            }
            _ => JwsReason::try_from(error.kind()),
        };
        let made = reason.ok().map(|reason| {
            Made::of(
                Self {
                    reason,
                    refusal: error,
                },
                &error,
            )
        });
        made.map(Made::thrown)
            .ok_or(unknown)
            .unwrap_or_else(failure::uncased)
    }
}

/// A token that was refused turns into the problem its sender sees, under
/// the code the caller gives it, as the crate explains it.
#[cfg(feature = "problem")]
#[php_impl_interface]
impl Explain for JwsError {
    fn explain(&self, code: &Code) -> Result<Problem, PhpException> {
        Ok(explained(&self.refusal, code))
    }
}
