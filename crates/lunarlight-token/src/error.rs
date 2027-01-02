//! Why a token is refused, or could not be made.

use lunarlight_crypto::CryptoError;
use lunarlight_rand::RandomError;
use lunarlight_said::Message;

use crate::code::{FEWEST_DIGITS, MOST_DIGITS};
use crate::format::{MOST_LIFE, MOST_NAME_BYTES, MOST_SUBJECT_BYTES};
use crate::keys::FEWEST_KEY_BYTES;
use crate::messages;
use crate::totp::{
    MOST_TOTP_DIGITS, MOST_TOTP_SECRET_BYTES, MOST_TOTP_STEP, TOTP_DIGITS, TOTP_FEWEST_SECRET_BYTES,
};

/// What went wrong.
///
/// The first ten are refusals of a presented token, in the order
/// [`Keys::read`](crate::Keys::read) asks; [`refused`](Kind::refused) tells
/// them from the rest, which are the caller's own input and the host's
/// ports. None of them holds a part of a token.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Kind {
    /// The token is not written as a token is: too long, no JWS in its
    /// compact form, or, once its signature holds, without the claims of a
    /// token or with one outside its bounds.
    Malformed,
    /// The token names a key id none of the keys has, or names none.
    UnknownKey,
    /// The token asks to be checked otherwise than its key is: its `alg` is
    /// another than the key's, `none` among them, or its header marks an
    /// extension as critical, and none is understood here.
    WrongAlgorithm,
    /// The token's signature is not its key's of what it says.
    BadSignature,
    /// The token was made for another purpose than the one expected, or is
    /// another kind of JWT: its `typ` is not the purpose's.
    WrongPurpose,
    /// The token was made by another issuer than the one expected, or does
    /// not say which.
    WrongIssuer,
    /// The token is for others than the reader, or does not say it is for
    /// the one the reader names.
    WrongAudience,
    /// The token is issued, or valid, later than now and the leeway.
    NotYetValid,
    /// The token expired, the leeway past.
    Expired,
    /// The token was used before: the caller's store held its hash.
    AlreadyUsed,
    /// A key id is not 1 to [`MOST_NAME_BYTES`](crate::MOST_NAME_BYTES) of
    /// the ASCII letters, digits, `-` and `_`, or is given to two keys.
    BadKeyId,
    /// A shared key is shorter than
    /// [`FEWEST_KEY_BYTES`](crate::FEWEST_KEY_BYTES): a key that can be
    /// guessed signs anything.
    WeakKey,
    /// A key is not one a token is signed or read with: an Ed25519 key was
    /// asked for, and it is of another kind.
    WrongKey,
    /// The purpose asked for is not 1 to
    /// [`MOST_NAME_BYTES`](crate::MOST_NAME_BYTES) of the ASCII letters,
    /// digits, `-` and `_`, or a token asked for would be of a standard's
    /// type, one of [`STANDARD_TYPES`](crate::STANDARD_TYPES).
    BadPurpose,
    /// How long a token lasts is less than a second, or more than
    /// [`MOST_LIFE`](crate::MOST_LIFE).
    BadLasts,
    /// The subject is empty, or longer than
    /// [`MOST_SUBJECT_BYTES`](crate::MOST_SUBJECT_BYTES).
    BadSubject,
    /// The issuer a token is made or read by is empty, or longer than
    /// [`MOST_SUBJECT_BYTES`](crate::MOST_SUBJECT_BYTES).
    BadIssuer,
    /// The audience a token is made for or read as is empty, or longer than
    /// [`MOST_SUBJECT_BYTES`](crate::MOST_SUBJECT_BYTES).
    BadAudience,
    /// The clock reads a time no token is written at: before 1970, or so
    /// late that the token would expire past
    /// [`MOST_SECOND`](crate::MOST_SECOND).
    BadTime,
    /// A kept hash is not `sha256:` and 64 lowercase hex digits, or, read by
    /// [`Hash::read_hex`](crate::Hash::read_hex), not those digits alone.
    BadHash,
    /// A code is asked to have fewer than
    /// [`FEWEST_DIGITS`](crate::FEWEST_DIGITS) or more than
    /// [`MOST_DIGITS`](crate::MOST_DIGITS) digits, or a TOTP code fewer than
    /// [`TOTP_DIGITS`](crate::TOTP_DIGITS) or more than
    /// [`MOST_TOTP_DIGITS`](crate::MOST_TOTP_DIGITS).
    BadDigits,
    /// A code to be kept is not as many ASCII digits as the codes have.
    BadCode,
    /// A kept code is not `hmac-sha256:` and 64 lowercase hex digits.
    BadKept,
    /// A TOTP secret is not base32 of whole bytes, or is fewer than
    /// [`TOTP_FEWEST_SECRET_BYTES`](crate::TOTP_FEWEST_SECRET_BYTES) or more
    /// than [`MOST_TOTP_SECRET_BYTES`](crate::MOST_TOTP_SECRET_BYTES) bytes.
    BadSecret,
    /// A TOTP step, one to work a code out at or one taken before, is not a
    /// whole number from 0 to [`MOST_TOTP_STEP`](crate::MOST_TOTP_STEP).
    BadStep,
    /// The issuer or the account an authenticator app lists a code under is
    /// empty, longer than [`MOST_SUBJECT_BYTES`](crate::MOST_SUBJECT_BYTES),
    /// or holds a `:`.
    BadLabel,
    /// The signer or the verifier could not sign or check with the key, as
    /// its [`CryptoError`] says, or a code's HMAC came back of another
    /// length than a SHA-256 digest.
    Crypto,
    /// No random bytes could be drawn for a token's `jti` or for the token.
    Unrandom,
}

impl Kind {
    /// The kind's name, in `snake_case`: what a caller logs and matches on,
    /// whatever the message is worded as, and what a vector expects.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Malformed => "malformed",
            Self::UnknownKey => "unknown_key",
            Self::WrongAlgorithm => "wrong_algorithm",
            Self::BadSignature => "bad_signature",
            Self::WrongPurpose => "wrong_purpose",
            Self::WrongIssuer => "wrong_issuer",
            Self::WrongAudience => "wrong_audience",
            Self::NotYetValid => "not_yet_valid",
            Self::Expired => "expired",
            Self::AlreadyUsed => "already_used",
            Self::BadKeyId => "bad_key_id",
            Self::WeakKey => "weak_key",
            Self::WrongKey => "wrong_key",
            Self::BadPurpose => "bad_purpose",
            Self::BadLasts => "bad_lasts",
            Self::BadSubject => "bad_subject",
            Self::BadIssuer => "bad_issuer",
            Self::BadAudience => "bad_audience",
            Self::BadTime => "bad_time",
            Self::BadHash => "bad_hash",
            Self::BadDigits => "bad_digits",
            Self::BadCode => "bad_code",
            Self::BadKept => "bad_kept",
            Self::BadSecret => "bad_secret",
            Self::BadStep => "bad_step",
            Self::BadLabel => "bad_label",
            Self::Crypto => "crypto",
            Self::Unrandom => "unrandom",
        }
    }

    /// Whether it refuses a presented token, which its holder is told of,
    /// rather than the caller's own input or a port that failed, which is
    /// the application's to fix.
    #[must_use]
    pub const fn refused(self) -> bool {
        matches!(
            self,
            Self::Malformed
                | Self::UnknownKey
                | Self::WrongAlgorithm
                | Self::BadSignature
                | Self::WrongPurpose
                | Self::WrongIssuer
                | Self::WrongAudience
                | Self::NotYetValid
                | Self::Expired
                | Self::AlreadyUsed
        )
    }
}

impl Kind {
    fn message(self) -> Message<'static> {
        match self {
            Self::Malformed => messages::refused_malformed(),
            Self::UnknownKey => messages::refused_unknown_key(),
            Self::WrongAlgorithm => messages::refused_wrong_algorithm(),
            Self::BadSignature => messages::refused_bad_signature(),
            Self::WrongPurpose => messages::refused_wrong_purpose(),
            Self::WrongIssuer => messages::refused_wrong_issuer(),
            Self::WrongAudience => messages::refused_wrong_audience(),
            Self::NotYetValid => messages::refused_not_yet_valid(),
            Self::Expired => messages::refused_expired(),
            Self::AlreadyUsed => messages::refused_already_used(),
            Self::BadKeyId => messages::unmade_bad_key_id(MOST_NAME_BYTES),
            Self::WeakKey => messages::unmade_weak_key(FEWEST_KEY_BYTES),
            Self::WrongKey => messages::unmade_wrong_key(),
            Self::BadPurpose => messages::unmade_bad_purpose(MOST_NAME_BYTES),
            Self::BadLasts => messages::unmade_bad_lasts(MOST_LIFE.as_secs()),
            Self::BadSubject => messages::unmade_bad_subject(MOST_SUBJECT_BYTES),
            Self::BadIssuer => messages::unmade_bad_issuer(MOST_SUBJECT_BYTES),
            Self::BadAudience => messages::unmade_bad_audience(MOST_SUBJECT_BYTES),
            Self::BadTime => messages::unmade_bad_time(),
            Self::BadHash => messages::unmade_bad_hash(),
            Self::BadDigits => messages::unmade_bad_digits(
                FEWEST_DIGITS,
                MOST_DIGITS,
                TOTP_DIGITS,
                MOST_TOTP_DIGITS,
            ),
            Self::BadCode => messages::unmade_bad_code(),
            Self::BadKept => messages::unmade_bad_kept(),
            Self::BadSecret => {
                messages::unmade_bad_secret(TOTP_FEWEST_SECRET_BYTES, MOST_TOTP_SECRET_BYTES)
            }
            Self::BadStep => messages::unmade_bad_step(MOST_TOTP_STEP),
            Self::BadLabel => messages::unmade_bad_label(MOST_SUBJECT_BYTES),
            Self::Crypto => messages::unmade_crypto(),
            Self::Unrandom => lunarlight_said::refused::unrandom().into(),
        }
    }
}

lunarlight_said::says!(Kind);

/// Why a token is refused, or could not be made.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Error {
    reason: Kind,
    cause: Option<Cause>,
}

/// What a port said, where one failed.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Cause {
    Crypto(CryptoError),
    Random(RandomError),
}

impl Error {
    /// The error of `reason`.
    pub(crate) const fn new(reason: Kind) -> Self {
        Self {
            reason,
            cause: None,
        }
    }

    /// The signer or the verifier failed, as `error` says.
    pub(crate) const fn crypto(error: CryptoError) -> Self {
        Self {
            reason: Kind::Crypto,
            cause: Some(Cause::Crypto(error)),
        }
    }

    /// No random bytes were drawn, as `error` says.
    pub(crate) const fn random(error: RandomError) -> Self {
        Self {
            reason: Kind::Unrandom,
            cause: Some(Cause::Random(error)),
        }
    }

    /// What went wrong.
    #[must_use]
    pub const fn reason(&self) -> Kind {
        self.reason
    }

    /// The name of what went wrong, in `snake_case`, the same in every
    /// language.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.reason.name()
    }

    /// What the signer or the verifier said, where it failed.
    #[must_use]
    pub const fn cause(&self) -> Option<&CryptoError> {
        match &self.cause {
            Some(Cause::Crypto(error)) => Some(error),
            _ => None,
        }
    }
}

impl From<Kind> for Error {
    fn from(reason: Kind) -> Self {
        Self::new(reason)
    }
}

impl Error {
    fn message(&self) -> Message<'_> {
        match &self.cause {
            Some(Cause::Crypto(error)) => messages::because_crypto(error).into_owned(),
            Some(Cause::Random(error)) => {
                lunarlight_said::refused::unrandom_because(error).into_owned()
            }
            None => self.reason.message(),
        }
    }
}

lunarlight_said::says!(Error);

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match &self.cause {
            Some(Cause::Crypto(error)) => Some(error),
            Some(Cause::Random(error)) => Some(error),
            None => None,
        }
    }
}

#[cfg(test)]
mod tests;
