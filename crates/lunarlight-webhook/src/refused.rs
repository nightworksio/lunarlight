//! Why a delivery is refused.

use std::fmt;

use lunarlight_crypto::KeyError;

use crate::seen::SeenError;

/// Why a delivery is refused.
///
/// It says what is wrong in words an operator can act on, and nothing an
/// attacker can: never which byte of a signature differed, and never a value
/// that was presented. A header is named, because its name is in the vendor's
/// documentation.
///
/// Whoever answers the request answers every one of these the same way, such
/// as with a 401, and keeps the reason for its own log.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Refused {
    /// The delivery does not carry what the scheme signs with.
    Missing {
        /// The header, or the field of the body.
        what: String,
    },
    /// A header that has one value was sent more than once, so which value
    /// counts would depend on who reads it.
    Repeated {
        /// The header.
        what: String,
    },
    /// What the scheme signs with is there, and not in its form.
    Malformed {
        /// The header, or the field of the body.
        what: String,
    },
    /// No key that was given made the signature, or the token is another.
    WrongSignature,
    /// The delivery is authentic, and was signed too long ago or too far
    /// ahead. A clock that is wrong looks the same as a replay.
    OutsideTolerance,
    /// The delivery was accepted before.
    Replayed,
    /// Nothing in the delivery says which delivery it is, so whether it was
    /// accepted before cannot be known.
    Unidentified,
    /// Whether the delivery was accepted before could not be asked or kept.
    Unkept {
        /// What the store said, without the credentials it may quote.
        reason: SeenError,
    },
    /// No key was given to check with.
    NoKey,
    /// None of the keys verifies it, and at least one is not written the way
    /// the scheme writes a key, or is one the verifier refuses: a setting to
    /// correct.
    UnusableKey,
    /// The delivery names a key that was not given.
    UnknownKey,
    /// The scheme signs the address the delivery was sent to, and it was not
    /// given. See [`verify_sent`](crate::verify_sent).
    Unaddressed,
    /// A token is signed with an algorithm that is not accepted, or that its
    /// key is not for.
    Algorithm,
    /// A token was issued by someone else.
    WrongIssuer,
    /// A token was issued for someone else.
    WrongAudience,
    /// A token was issued to another account.
    WrongAccount,
    /// A token was issued for another sign-in than the one it was asked for
    /// in: its nonce is another.
    WrongNonce,
    /// A token says the user signed in longer ago than is accepted.
    StaleSignIn,
    /// A claim of a token does not match the pattern it is held to.
    WrongClaim {
        /// The claim, by the name it was given a pattern under.
        what: String,
    },
}

/// A set of keys that cannot be read, such as one that is not a JSON object
/// with a list of `keys`, is a key that cannot be used: a setting to
/// correct.
impl From<KeyError> for Refused {
    fn from(_: KeyError) -> Self {
        Self::UnusableKey
    }
}

impl Refused {
    /// The kind of the refusal, in `snake_case`: the name it has in every
    /// language, whatever its message is worded as.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Missing { .. } => "missing",
            Self::Repeated { .. } => "repeated",
            Self::Malformed { .. } => "malformed",
            Self::WrongSignature => "wrong_signature",
            Self::OutsideTolerance => "outside_tolerance",
            Self::Replayed => "replayed",
            Self::Unidentified => "unidentified",
            Self::Unkept { .. } => "unkept",
            Self::NoKey => "no_key",
            Self::UnusableKey => "unusable_key",
            Self::UnknownKey => "unknown_key",
            Self::Unaddressed => "unaddressed",
            Self::Algorithm => "algorithm",
            Self::WrongIssuer => "wrong_issuer",
            Self::WrongAudience => "wrong_audience",
            Self::WrongAccount => "wrong_account",
            Self::WrongNonce => "wrong_nonce",
            Self::StaleSignIn => "stale_sign_in",
            Self::WrongClaim { .. } => "wrong_claim",
        }
    }
}

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing { what } => write!(f, "the delivery carries no {what}"),
            Self::Repeated { what } => write!(f, "the delivery carries {what} more than once"),
            Self::Malformed { what } => write!(f, "the delivery's {what} is not in its form"),
            Self::WrongSignature => f.write_str("no key verifies the delivery"),
            Self::OutsideTolerance => f.write_str(
                "the delivery was signed too long ago or too far ahead; check that this clock is right",
            ),
            Self::Replayed => f.write_str("the delivery was accepted before"),
            Self::Unidentified => {
                f.write_str("nothing signed in the delivery says which delivery it is")
            }
            Self::Unkept { reason } => write!(
                f,
                "whether the delivery was accepted before could not be kept: {reason}"
            ),
            Self::NoKey => f.write_str("there is no key to verify the delivery with"),
            Self::UnusableKey => {
                f.write_str("a key is not written the way this vendor writes its keys")
            }
            Self::UnknownKey => f.write_str("the delivery names a key that is not known here"),
            Self::Unaddressed => {
                f.write_str("the vendor signs the address it sends to, which was not given")
            }
            Self::Algorithm => {
                f.write_str("the token is signed with an algorithm that is not accepted")
            }
            Self::WrongIssuer => f.write_str("the token was issued by someone else"),
            Self::WrongAudience => f.write_str("the token was issued for someone else"),
            Self::WrongAccount => f.write_str("the token was issued to another account"),
            Self::WrongNonce => f.write_str("the token was issued for another sign-in"),
            Self::StaleSignIn => {
                f.write_str("the token says the user signed in longer ago than is accepted")
            }
            Self::WrongClaim { what } => {
                write!(f, "the token carries no accepted value of the claim {what}")
            }
        }
    }
}

impl std::error::Error for Refused {}

#[cfg(test)]
mod tests;
