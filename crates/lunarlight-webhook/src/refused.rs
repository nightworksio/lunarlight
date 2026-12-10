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
    /// The delivery is authentic, and its time is not accepted, for the
    /// reason `timing` names: signed too long ago or too far ahead, or a
    /// token's times that do not hold. A clock that is wrong looks the same
    /// as a replay.
    ///
    /// Every time is judged once the signature holds, so the reason tells
    /// a forger nothing; [`Rules::screen`](crate::openid::Rules::screen),
    /// which a caller asks for, is the one place it is told before.
    OutsideTolerance {
        /// Which of the times is not accepted.
        timing: Timing,
    },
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
    /// A token is signed with an algorithm that is not accepted.
    Algorithm,
    /// A token's header marks a member as critical, with `crit`: it asks
    /// for an extension that is not understood here.
    Critical,
    /// The key a token names is not one for the algorithm it is signed
    /// with, by its kind, its `alg` or its `use`, or is an RSA key shorter
    /// than the rules take ([`Rules::fewest_rsa_bits`](crate::openid::Rules::fewest_rsa_bits)).
    UnfitKey,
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

/// Which of a delivery's times is not accepted, beside
/// [`Refused::OutsideTolerance`].
///
/// A scheme that signs a time is [`Timing::Expired`] or
/// [`Timing::IssuedAhead`]; a token's times may each be refused for one of
/// their own, in the order they are asked: what it lacks or does not write
/// as a time, then its expiry, its `nbf`, its `iat`, and last how its times
/// stand to each other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Timing {
    /// Its time, or its expiry with the leeway, is past.
    Expired,
    /// It is not valid yet: its `nbf` is ahead, past the leeway.
    NotYet,
    /// It was signed or issued ahead of this clock, past the leeway.
    IssuedAhead,
    /// It expires before it was issued.
    Backward,
    /// It is valid for longer than the rules take, from its `iat` to its
    /// `exp`.
    TooLong,
    /// It says no time it expires.
    NoExpiry,
    /// It says no time it was issued, where one is asked for.
    NoIssue,
    /// A time it says is not a whole number of seconds from 1970 to
    /// 2^53 - 1, the most every language reads exactly.
    NotWhole,
}

impl Timing {
    /// Every timing, in the order its variant is declared.
    pub const ALL: [Self; 8] = [
        Self::Expired,
        Self::NotYet,
        Self::IssuedAhead,
        Self::Backward,
        Self::TooLong,
        Self::NoExpiry,
        Self::NoIssue,
        Self::NotWhole,
    ];

    /// The timing's name, in `snake_case`: the same in every language.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Expired => "expired",
            Self::NotYet => "not_yet",
            Self::IssuedAhead => "issued_ahead",
            Self::Backward => "backward",
            Self::TooLong => "too_long",
            Self::NoExpiry => "no_expiry",
            Self::NoIssue => "no_issue",
            Self::NotWhole => "not_whole",
        }
    }
}

/// What the delivery is, after "it": a sentence's end.
impl fmt::Display for Timing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Expired => "was signed too long ago, or has expired",
            Self::NotYet => "is not valid yet",
            Self::IssuedAhead => "was signed or issued ahead of this clock",
            Self::Backward => "expires before it was issued",
            Self::TooLong => "is valid for longer than is accepted",
            Self::NoExpiry => "says no time it expires",
            Self::NoIssue => "says no time it was issued",
            Self::NotWhole => "says a time that is not a whole number of seconds from 1970",
        })
    }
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
            Self::OutsideTolerance { .. } => "outside_tolerance",
            Self::Replayed => "replayed",
            Self::Unidentified => "unidentified",
            Self::Unkept { .. } => "unkept",
            Self::NoKey => "no_key",
            Self::UnusableKey => "unusable_key",
            Self::UnknownKey => "unknown_key",
            Self::Unaddressed => "unaddressed",
            Self::Algorithm => "algorithm",
            Self::Critical => "critical",
            Self::UnfitKey => "unfit_key",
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
            Self::OutsideTolerance { timing } => {
                write!(f, "the delivery's time is not accepted: it {timing}")
            }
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
            Self::Critical => f.write_str(
                "the token marks a member of its header as critical, an extension that is not understood",
            ),
            Self::UnfitKey => f.write_str(
                "the key the token names is not one for its algorithm, or is shorter than the RSA keys the rules take",
            ),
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
