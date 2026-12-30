//! `Lunarlight\OAuth\Refused` and its `RefusedKind`: why an access token
//! is not taken. It names what is wrong and never a part of the token.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::Zval;
use lunarlight_said::Says as _;

use super::{BearerFault, OAuthError};
use crate::entries::runtime_exception;
use crate::failure;
#[cfg(feature = "problem")]
use crate::problem::made::explained_if_made;
#[cfg(feature = "problem")]
use crate::problem::{Code, Explain, PhpInterfaceExplain, Problem};
use crate::thrown::{Made, thrown_by_factories, unmade_object};

/// Why an access token is not taken, by the name each has in every
/// language. Each but the last is the token's own fault.
#[php_enum]
#[php(name = "Lunarlight\\OAuth\\RefusedKind")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RefusedKind {
    /// It is not in its form: no JWS in the compact form, one whose header
    /// marks a member as critical, claims that are no JSON object, one that
    /// names a member twice, lacks a claim RFC 9068 requires or has one of
    /// another type; or a text that is no bearer token.
    #[default]
    #[php(value = "malformed")]
    Malformed,
    /// It does not say it is an access token: its `typ` is not `at+jwt`,
    /// as an ID token's is not, or nothing its issuer's `TokenForm` names
    /// tells it from an ID token; or its issuer says it is of another type.
    #[php(value = "wrong_type")]
    WrongType,
    /// It is signed with an algorithm the API does not take.
    #[php(value = "wrong_algorithm")]
    WrongAlgorithm,
    /// It is of no issuer the API names, or its issuer does not say so.
    #[php(value = "wrong_issuer")]
    WrongIssuer,
    /// It is bound to a key, by a `cnf` or as a `DPoP` token (RFC 9449),
    /// and so is no bearer token.
    #[php(value = "bound")]
    Bound,
    /// It is not meant for the API.
    #[php(value = "wrong_audience")]
    WrongAudience,
    /// It has expired.
    #[php(value = "expired")]
    Expired,
    /// It is not valid yet, or was issued in the future.
    #[php(value = "not_yet_valid")]
    NotYetValid,
    /// It names a key its issuer does not publish.
    #[php(value = "unknown_key")]
    UnknownKey,
    /// The key it names is not one for its algorithm, or cannot be used.
    #[php(value = "unfit_key")]
    UnfitKey,
    /// Its signature is not its key's.
    #[php(value = "wrong_signature")]
    WrongSignature,
    /// Its issuer says it is not active: it expired, was revoked, or is
    /// none the issuer knows (RFC 7662, section 2.2).
    #[php(value = "inactive")]
    Inactive,
    /// It is good, and lacks a scope that was asked for.
    #[php(value = "insufficient_scope")]
    InsufficientScope,
    /// It could not be checked, as `$unchecked` says: the API answers that
    /// it cannot serve the request, and not that the token is bad.
    #[php(value = "unchecked")]
    Unchecked,
}

/// Why an access token is not taken. Whoever presented it is told what
/// `$fault` says; which kind it was is for the API's log. One that could
/// not be checked has the `OAuthError` that says why before it.
#[php_class]
#[php(name = "Lunarlight\\OAuth\\Refused")]
#[php(extends(ce = runtime_exception, stub = "\\RuntimeException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = thrown_by_factories)]
#[derive(Default)]
pub struct Refused {
    kind: RefusedKind,
    /// None where PHP made it with no constructor, which it never does of a
    /// final class of an extension.
    refused: Option<lunarlight_oauth::Refused>,
}

#[php_impl]
impl Refused {
    /// Why it is not taken.
    #[php(getter)]
    pub fn get_kind(&self) -> RefusedKind {
        self.kind
    }

    /// What the API's challenge names as wrong (RFC 6750, section 3.1):
    /// nothing for a token that was not checked, whose request is answered
    /// with a server's error and no challenge.
    #[php(getter)]
    pub fn get_fault(&self) -> Option<BearerFault> {
        BearerFault::of(self.refused.as_ref()?.fault()?)
    }

    /// Why it could not be checked, where it could not: the `OAuthError`
    /// of the request for its issuer's keys, or of the issuer asked after
    /// it.
    ///
    /// # Errors
    ///
    /// Memory for the object.
    #[php(getter)]
    pub fn get_unchecked(&self) -> Result<Option<Zval>, PhpException> {
        let unchecked = self
            .refused
            .as_ref()
            .and_then(lunarlight_oauth::Refused::unchecked);
        let unchecked = unchecked.cloned();
        unchecked
            .map(|error| OAuthError::object(error, None))
            .transpose()
    }

    /// Why it is not taken, in `snake_case`: the name of the kind, the same
    /// in every language.
    pub fn kind(&self) -> &'static str {
        self.kind.into()
    }
}

impl Refused {
    /// The crate's refusal, to be thrown, with `previous` before an
    /// `OAuthError` of a token that was not checked: what the sender threw.
    pub(super) fn thrown(
        refused: lunarlight_oauth::Refused,
        previous: Option<Zval>,
    ) -> PhpException {
        Self::made(refused, previous).map_or_else(std::convert::identity, Made::thrown)
    }

    /// The crate's refusal it holds.
    ///
    /// # Errors
    ///
    /// An `Error` where it holds none, which only an object PHP made with
    /// no constructor does, and PHP makes none of a final class of the
    /// extension.
    pub(super) fn held(&self) -> Result<&lunarlight_oauth::Refused, PhpException> {
        self.refused.as_ref().ok_or_else(unmade_object)
    }

    /// The crate's refusal as an exception: one that could not be checked
    /// has the `OAuthError` that says why before it, and before that what
    /// the sender threw.
    ///
    /// # Errors
    ///
    /// An `Error` that names a kind PHP has no case for yet, which no build
    /// of the extension's own crate makes: it is made before it is known to
    /// be needed, as a closure for it would be code no refusal runs.
    fn made(
        refused: lunarlight_oauth::Refused,
        previous: Option<Zval>,
    ) -> Result<Made<Self>, PhpException> {
        let unknown = failure::uncased(refused.kind());
        let kind = RefusedKind::try_from(refused.kind()).or(Err(unknown))?;
        let unchecked = refused.unchecked().cloned();
        let before = unchecked
            .map(|error| OAuthError::object(error, previous))
            .transpose()?;
        Ok(Made {
            message: refused.to_string(),
            said: Some(refused.said().into_owned()),
            fields: Self {
                kind,
                refused: Some(refused),
            },
            previous: before,
        })
    }
}

/// A refusal turns into the problem its reader sees, under the code the
/// caller gives it, as the crate explains it.
#[cfg(feature = "problem")]
#[php_impl_interface]
impl Explain for Refused {
    fn explain(&self, code: &Code) -> Result<Problem, PhpException> {
        explained_if_made(self.refused.as_ref(), code)
    }
}
