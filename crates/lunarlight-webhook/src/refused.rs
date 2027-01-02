//! Why a delivery is refused.

use lunarlight_crypto::KeyError;
use lunarlight_said::Message;

use crate::messages;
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
pub enum VerifyError {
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
    /// a forger nothing; the screen of `lunarlight-openid`'s rules, which a
    /// caller asks for, is the one place it is told before.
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
    /// than the rules of `lunarlight-openid` take.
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
/// [`VerifyError::OutsideTolerance`].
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
impl Timing {
    const fn message(self) -> Message<'static> {
        match self {
            Self::Expired => messages::timing_expired(),
            Self::NotYet => messages::timing_not_yet(),
            Self::IssuedAhead => messages::timing_issued_ahead(),
            Self::Backward => messages::timing_backward(),
            Self::TooLong => messages::timing_too_long(),
            Self::NoExpiry => messages::timing_no_expiry(),
            Self::NoIssue => messages::timing_no_issue(),
            Self::NotWhole => messages::timing_not_whole(),
        }
    }
}

lunarlight_said::says!(Timing);

/// A set of keys that cannot be read, such as one that is not a JSON object
/// with a list of `keys`, is a key that cannot be used: a setting to
/// correct.
impl From<KeyError> for VerifyError {
    fn from(_: KeyError) -> Self {
        Self::UnusableKey
    }
}

/// A token the Bot Framework sends is checked under `lunarlight-openid`'s
/// rules, and refused as a delivery is: each of its refusals is the one of
/// the same kind here, and each timing the one of the same name.
#[cfg(feature = "id-token")]
impl From<lunarlight_openid::TokenError> for VerifyError {
    fn from(refused: lunarlight_openid::TokenError) -> Self {
        use lunarlight_openid::TokenError as Token;
        match refused {
            Token::Malformed { what } => Self::Malformed { what },
            Token::WrongSignature => Self::WrongSignature,
            Token::OutsideTolerance { timing } => Self::OutsideTolerance {
                timing: timing.into(),
            },
            Token::UnknownKey => Self::UnknownKey,
            Token::Algorithm => Self::Algorithm,
            Token::Critical => Self::Critical,
            Token::UnfitKey => Self::UnfitKey,
            Token::WrongIssuer => Self::WrongIssuer,
            Token::WrongAudience => Self::WrongAudience,
            Token::WrongNonce => Self::WrongNonce,
            Token::StaleSignIn => Self::StaleSignIn,
            Token::WrongClaim { what } => Self::WrongClaim { what },
            // `Token::UnusableKey`, and any refusal `openid` adds: a key
            // that cannot be used is a setting to correct.
            _ => Self::UnusableKey,
        }
    }
}

#[cfg(feature = "id-token")]
impl From<lunarlight_openid::Timing> for Timing {
    fn from(timing: lunarlight_openid::Timing) -> Self {
        use lunarlight_openid::Timing as Token;
        match timing {
            Token::Expired => Self::Expired,
            Token::NotYet => Self::NotYet,
            Token::IssuedAhead => Self::IssuedAhead,
            Token::Backward => Self::Backward,
            Token::TooLong => Self::TooLong,
            Token::NoExpiry => Self::NoExpiry,
            Token::NoIssue => Self::NoIssue,
            // `Token::NotWhole`, and any timing `openid` adds: a time that
            // is not read as one.
            _ => Self::NotWhole,
        }
    }
}

impl VerifyError {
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

impl VerifyError {
    fn message(&self) -> Message<'_> {
        match self {
            Self::Missing { what } => messages::refused_missing(what),
            Self::Repeated { what } => messages::refused_repeated(what),
            Self::Malformed { what } => messages::refused_malformed(what),
            Self::WrongSignature => messages::refused_wrong_signature(),
            Self::OutsideTolerance { timing } => messages::refused_outside_tolerance(timing),
            Self::Replayed => messages::refused_replayed(),
            Self::Unidentified => messages::refused_unidentified(),
            Self::Unkept { reason } => messages::refused_unkept(reason),
            Self::NoKey => messages::refused_no_key(),
            Self::UnusableKey => messages::refused_unusable_key(),
            Self::UnknownKey => messages::refused_unknown_key(),
            Self::Unaddressed => messages::refused_unaddressed(),
            Self::Algorithm => messages::refused_algorithm(),
            Self::Critical => messages::refused_critical(),
            Self::UnfitKey => messages::refused_unfit_key(),
            Self::WrongIssuer => messages::refused_wrong_issuer(),
            Self::WrongAudience => messages::refused_wrong_audience(),
            Self::WrongAccount => messages::refused_wrong_account(),
            Self::WrongNonce => messages::refused_wrong_nonce(),
            Self::StaleSignIn => messages::refused_stale_sign_in(),
            Self::WrongClaim { what } => messages::refused_wrong_claim(what),
        }
    }
}

lunarlight_said::says!(VerifyError);

impl std::error::Error for VerifyError {}

#[cfg(test)]
mod tests;
