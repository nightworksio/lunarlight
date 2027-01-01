//! `Lunarlight\Token\TokenError` and its `Reason`. It holds no part of a
//! token, a code or a key.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::Zval;
use lunarlight_said::Says as _;
use lunarlight_token::Error;

use crate::crypto::Failure;
use crate::entries::runtime_exception;
use crate::failure;
#[cfg(feature = "problem")]
use crate::problem::made::explained_if_made;
#[cfg(feature = "problem")]
use crate::problem::{Code, Explain, PhpInterfaceExplain, Problem};
use crate::thrown::{Made, thrown_by_factories};

/// Why a token or a code is refused, or could not be made, by the name each
/// has in every language. The first ten are refusals of a presented token.
#[php_enum]
#[php(name = "Lunarlight\\Token\\Reason")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Reason {
    /// The token is not written as a token is, or, once its signature holds,
    /// a claim of it is not there or outside its bounds.
    #[default]
    #[php(value = "malformed")]
    Malformed,
    /// The token names a key that is not held, or names none.
    #[php(value = "unknown_key")]
    UnknownKey,
    /// The token asks to be checked otherwise than its key is.
    #[php(value = "wrong_algorithm")]
    WrongAlgorithm,
    /// The token's signature is not its key's.
    #[php(value = "bad_signature")]
    BadSignature,
    /// The token was made for another purpose.
    #[php(value = "wrong_purpose")]
    WrongPurpose,
    /// The token was made by another issuer, or does not say which.
    #[php(value = "wrong_issuer")]
    WrongIssuer,
    /// The token is for another audience, or does not say for which.
    #[php(value = "wrong_audience")]
    WrongAudience,
    /// The token is not valid yet.
    #[php(value = "not_yet_valid")]
    NotYetValid,
    /// The token has expired.
    #[php(value = "expired")]
    Expired,
    /// The token was used before.
    #[php(value = "already_used")]
    AlreadyUsed,
    /// A key id is not 1 to 64 letters, digits, `-` and `_`, or names two
    /// keys.
    #[php(value = "bad_key_id")]
    BadKeyId,
    /// A shared key is shorter than `Keys::FEWEST_KEY_BYTES`.
    #[php(value = "weak_key")]
    WeakKey,
    /// The key is not an Ed25519 key.
    #[php(value = "wrong_key")]
    WrongKey,
    /// The purpose is not 1 to 64 letters, digits, `-` and `_`, or is a
    /// standard type of JWT.
    #[php(value = "bad_purpose")]
    BadPurpose,
    /// A token lasts from a second to `Mint::MOST_LIFE` seconds.
    #[php(value = "bad_lasts")]
    BadLasts,
    /// The subject is empty, or longer than `Mint::MOST_SUBJECT_BYTES`.
    #[php(value = "bad_subject")]
    BadSubject,
    /// The issuer is empty, or as long.
    #[php(value = "bad_issuer")]
    BadIssuer,
    /// The audience is empty, or as long.
    #[php(value = "bad_audience")]
    BadAudience,
    /// The clock reads a time no token is written at.
    #[php(value = "bad_time")]
    BadTime,
    /// A kept hash is not `sha256:` and 64 lowercase hex digits, or, read by
    /// `Hash::readHex()`, not those digits alone.
    #[php(value = "bad_hash")]
    BadHash,
    /// The codes are asked to have fewer or more digits than codes have.
    #[php(value = "bad_digits")]
    BadDigits,
    /// The code is not as many ASCII digits as the codes have.
    #[php(value = "bad_code")]
    BadCode,
    /// A kept code is not `hmac-sha256:` and 64 lowercase hex digits.
    #[php(value = "bad_kept")]
    BadKept,
    /// A TOTP secret is not base32 of 16 to 64 bytes.
    #[php(value = "bad_secret")]
    BadSecret,
    /// A TOTP step is not a whole number from 0 to `Totp::MOST_STEP`.
    #[php(value = "bad_step")]
    BadStep,
    /// An authenticator app's issuer or account is empty, too long, or holds
    /// a `:`.
    #[php(value = "bad_label")]
    BadLabel,
    /// The key could not sign or check the token, as `$failure` says.
    #[php(value = "crypto")]
    Crypto,
    /// No random bytes could be drawn.
    #[php(value = "unrandom")]
    Unrandom,
}

/// Why a token or a code is refused, or could not be made. Where the source
/// of random bytes threw, what it threw is the throwable before it.
#[php_class]
#[cfg_attr(
    feature = "problem",
    php(implements(crate::problem::PhpInterfaceRefusal))
)]
#[php(name = "Lunarlight\\Token\\TokenError")]
#[php(extends(ce = runtime_exception, stub = "\\RuntimeException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = thrown_by_factories)]
#[derive(Default)]
pub struct TokenError {
    reason: Reason,
    /// None where PHP made it with no constructor, which it never does of a
    /// final class of an extension.
    refusal: Option<Error>,
}

#[php_impl]
impl TokenError {
    /// What went wrong.
    #[php(getter)]
    pub fn get_reason(&self) -> Reason {
        self.reason
    }

    /// Whether it refuses what was presented, which its holder is told of,
    /// rather than the application's own input or a key, which is the
    /// application's to mend.
    #[php(getter)]
    pub fn get_refused(&self) -> bool {
        let refusal = self.refusal.as_ref();
        refusal.is_some_and(|refusal| refusal.reason().refused())
    }

    /// Why the key could not sign or check, where that is what went wrong.
    #[php(getter)]
    pub fn get_failure(&self) -> Option<Failure> {
        let cause = self.refusal.as_ref()?.cause()?;
        Failure::try_from(cause.kind()).ok()
    }

    /// What went wrong.
    pub fn reason(&self) -> Reason {
        self.reason
    }

    /// What went wrong, in `snake_case`: the name of the reason, the same in
    /// every language.
    pub fn kind(&self) -> &'static str {
        self.reason.into()
    }
}

impl TokenError {
    /// The crate's refusal, to be thrown, with `previous` before it: what the
    /// source of random bytes threw. One of a kind PHP has no case for yet is
    /// an `Error` that names it, which nothing PHP reaches makes.
    pub(super) fn after(refusal: Error, previous: Option<Zval>) -> PhpException {
        let unknown = refusal.kind();
        let made = Reason::try_from(refusal.kind()).ok().map(|reason| Made {
            message: refusal.to_string(),
            said: Some(refusal.said().into_owned()),
            fields: Self {
                reason,
                refusal: Some(refusal),
            },
            previous,
        });
        made.map(Made::thrown)
            .ok_or(unknown)
            .unwrap_or_else(failure::uncased)
    }

    /// The same, with nothing before it.
    pub(super) fn thrown(refusal: Error) -> PhpException {
        Self::after(refusal, None)
    }
}

/// A refusal turns into the problem its reader sees, under the code the
/// caller gives it, as the crate explains it.
#[cfg(feature = "problem")]
#[php_impl_interface]
impl Explain for TokenError {
    fn explain(&self, code: &Code) -> Result<Problem, PhpException> {
        explained_if_made(self.refusal.as_ref(), code)
    }
}
