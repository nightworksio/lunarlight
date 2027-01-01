//! `Lunarlight\OAuth\OAuthError` and its `Reason`: why a request cannot be
//! written, or an answer gives nothing to use. It holds what the service
//! named a refusal by and nothing it said about it, as the crate holds it.

use std::convert::identity;

use ext_php_rs::convert::IntoZval as _;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::Zval;
use lunarlight_oauth::Error;
use lunarlight_said::Says as _;

use crate::crypto::Failure;
use crate::entries::runtime_exception;
use crate::failure;
use crate::http::{BaseFault, Kind as _, answered_number, answered_text};
use crate::number::{ms, whole};
#[cfg(feature = "problem")]
use crate::problem::made::explained_if_made;
#[cfg(feature = "problem")]
use crate::problem::{Code, Explain, PhpInterfaceExplain, Problem};
use crate::thrown::{Made, thrown_by_factories};

/// Why nothing is answered where a future of the ports waits, which none of
/// the extension's does.
pub(super) const WAITED: (&str, &str) = ("nothing is answered", "a port did not answer at once");

/// Why a request cannot be written, or an answer gives nothing to use, by
/// the name each has in every language.
#[php_enum]
#[php(name = "Lunarlight\\OAuth\\Reason")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Reason {
    /// A value the caller gave cannot be sent as it is: empty where one is
    /// needed, a verifier or a state of characters OAuth does not take, or a
    /// parameter given twice.
    #[default]
    #[php(value = "bad_setting")]
    BadSetting,
    /// A URL is not one a credential may be sent to: not `https`, or `http`
    /// on another host than this machine's own, with a login, a fragment,
    /// or a query where none may be, as `$fault` says.
    #[php(value = "bad_url")]
    BadUrl,
    /// The service answered that it would not: a status that is no
    /// success, or a success that holds an error and no token.
    #[php(value = "refused")]
    Refused,
    /// The service's rate limit was reached, and it takes no more requests
    /// for a while: `429`.
    #[php(value = "rate_limited")]
    RateLimited,
    /// The service cannot answer now, and asked to be asked again later:
    /// `503`.
    #[php(value = "busy")]
    Busy,
    /// The answer is longer than is read, or was dropped for being so.
    #[php(value = "too_large")]
    TooLarge,
    /// The answer is not a JSON object read once, member by member, of the
    /// types its specification gives them; or the parameters a browser was
    /// sent back with are more than are read, repeat one, or hold no code.
    #[php(value = "malformed")]
    Malformed,
    /// The answer succeeded and holds no token, or no device code, that can
    /// be sent.
    #[php(value = "tokenless")]
    Tokenless,
    /// The answer names another issuer than the one asked.
    #[php(value = "wrong_issuer")]
    WrongIssuer,
    /// The metadata names another API than the one it was asked for.
    #[php(value = "wrong_resource")]
    WrongResource,
    /// The browser came back with another state than the one it was sent
    /// with, or with none.
    #[php(value = "wrong_state")]
    WrongState,
    /// The signer did not sign the assertion, as `$failure` says.
    #[php(value = "unsigned")]
    Unsigned,
    /// No random bytes could be drawn.
    #[php(value = "unrandom")]
    Unrandom,
    /// Nothing answered the request for a provider's keys or after a token:
    /// the sender threw, and what it threw is the throwable before it.
    #[php(value = "unanswered")]
    Unanswered,
    /// A token names a key its provider does not publish.
    #[php(value = "unknown_key")]
    UnknownKey,
    /// The key a token names is not one for the algorithm the token is
    /// signed with, or cannot be read; or the token names none, and its
    /// provider does not publish one alone.
    #[php(value = "unfit_key")]
    UnfitKey,
}

/// Why a request cannot be written, or an answer gives nothing to use: its
/// reason, and what the service named a refusal by. Where a sender or a
/// randomizer threw, what it threw is the throwable before it.
#[php_class]
#[cfg_attr(
    feature = "problem",
    php(implements(crate::problem::PhpInterfaceRefusal))
)]
#[php(name = "Lunarlight\\OAuth\\OAuthError")]
#[php(extends(ce = runtime_exception, stub = "\\RuntimeException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = thrown_by_factories)]
#[derive(Default)]
pub struct OAuthError {
    reason: Reason,
    /// None where PHP made it with no constructor, which it never does of a
    /// final class of an extension.
    refusal: Option<Error>,
}

#[php_impl]
impl OAuthError {
    /// What was wrong.
    #[php(getter)]
    pub fn get_reason(&self) -> Reason {
        self.reason
    }

    /// The status the service answered with, where it answered.
    #[php(getter)]
    pub fn get_status(&self) -> Option<i64> {
        answered_number(self.refusal.as_ref()?.status())
    }

    /// The error code a refusal named, such as `invalid_grant`, where it
    /// named one OAuth's way: a short word of lower-case letters and `_`.
    #[php(getter)]
    pub fn get_code(&self) -> Option<String> {
        answered_text(self.refusal.as_ref()?.code())
    }

    /// The first number of the `error_codes` some services add to a
    /// refusal, where there is one.
    #[php(getter)]
    pub fn get_number(&self) -> Option<i64> {
        self.refusal.as_ref()?.number().map(whole)
    }

    /// How many milliseconds a service that is busy, or whose rate limit
    /// was reached, asked to be left alone, by its `Retry-After`, where it
    /// said.
    #[php(getter)]
    pub fn get_retry_after(&self) -> Option<i64> {
        self.refusal.as_ref()?.retry_after().map(ms)
    }

    /// The most bytes of an answer that were read, where it was longer:
    /// the least of the request's bound and `Grant::MOST_ANSWER_BYTES`.
    #[php(getter)]
    pub fn get_most_bytes(&self) -> Option<i64> {
        self.refusal.as_ref()?.most().map(whole)
    }

    /// What is wrong with a URL that was refused, where the reason is
    /// `bad_url`: never the URL, which may hold a login.
    #[php(getter)]
    pub fn get_fault(&self) -> Option<BaseFault> {
        let fault = self.refusal.as_ref()?.fault()?;
        BaseFault::of(fault.kind())
    }

    /// The member of a service's metadata the error is about, such as
    /// `jwks_uri`, where it is one: a name the caller or the crate gave,
    /// never a word of the answer.
    #[php(getter)]
    pub fn get_endpoint(&self) -> Option<String> {
        self.refusal.as_ref()?.endpoint().map(str::to_owned)
    }

    /// Why the signer did not sign, where that is what was wrong.
    #[php(getter)]
    pub fn get_failure(&self) -> Option<Failure> {
        Failure::of(self.refusal.as_ref()?.crypto()?)
    }

    /// What was wrong.
    pub fn reason(&self) -> Reason {
        self.reason
    }

    /// What was wrong, in `snake_case`: the name of the reason, the same in
    /// every language.
    pub fn kind(&self) -> &'static str {
        self.reason.into()
    }
}

impl OAuthError {
    /// The crate's refusal, to be thrown.
    pub(crate) fn thrown(refusal: Error) -> PhpException {
        Self::after(Some(refusal), None)
    }

    /// The crate's refusal, to be thrown, with `previous` before it: what a
    /// sender or a source of random bytes threw. A future of the ports that
    /// waits is `None`: the ports here answer at once, so it is an `Error` no
    /// call makes.
    pub(crate) fn after(refusal: Option<Error>, previous: Option<Zval>) -> PhpException {
        refusal
            .map(|refusal| Self::made(refusal, previous).map_or_else(identity, Made::thrown))
            .ok_or(WAITED)
            .unwrap_or_else(failure::unmet)
    }

    /// The crate's refusal as an object, not thrown: why an access token
    /// could not be checked, which a `Refused` names.
    ///
    /// # Errors
    ///
    /// As `made`, and memory for the object.
    pub(super) fn object(refusal: Error, previous: Option<Zval>) -> Result<Zval, PhpException> {
        Ok(Self::made(refusal, previous)?.object()?.into_zval(false)?)
    }

    /// The crate's refusal as an exception.
    ///
    /// # Errors
    ///
    /// An `Error` that names a reason PHP has no case for yet, which no build
    /// of the extension's own crate makes.
    fn made(refusal: Error, previous: Option<Zval>) -> Result<Made<Self>, PhpException> {
        let reason = failure::cased(refusal.kind())?;
        Ok(Made {
            message: refusal.to_string(),
            said: Some(refusal.said().into_owned()),
            fields: Self {
                reason,
                refusal: Some(refusal),
            },
            previous,
        })
    }
}

/// A refusal turns into the problem its reader sees, under the code the
/// caller gives it, as the crate explains it.
#[cfg(feature = "problem")]
#[php_impl_interface]
impl Explain for OAuthError {
    fn explain(&self, code: &Code) -> Result<Problem, PhpException> {
        explained_if_made(self.refusal.as_ref(), code)
    }
}
