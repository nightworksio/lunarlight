//! Why a token is refused.

use lunarlight_said::Message;

use crate::messages;

/// Why a token is refused.
///
/// It says what is wrong in words an operator can act on, and nothing an
/// attacker can: never which byte of a signature differed, and never a
/// value a token says. A claim is named only by the name the caller gave
/// it a pattern under.
///
/// Whoever answers the request answers every one of these the same way, such
/// as with a 401, and keeps the reason for its own log.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum TokenError {
    /// The token, or a part of it, is not in its form.
    Malformed {
        /// The token, by its name in the protocol, such as `id_token`.
        what: String,
    },
    /// No key that was given made the signature.
    WrongSignature,
    /// The token is authentic, and its times do not hold, for the reason
    /// `timing` names. A clock that is wrong looks the same as a replay.
    ///
    /// Every time is judged once the signature holds, so the reason tells
    /// a forger nothing; [`Rules::screen`](crate::Rules::screen), which a
    /// caller asks for, is the one place it is told before.
    OutsideTolerance {
        /// Which of the times is not accepted.
        timing: Timing,
    },
    /// None of the keys verifies it, and the one it names is not written the
    /// way a key is written, or is one the verifier refuses: a setting to
    /// correct.
    UnusableKey,
    /// The token names a key that was not given.
    UnknownKey,
    /// The token is signed with an algorithm that is not accepted.
    Algorithm,
    /// The token's header marks a member as critical, with `crit`: it asks
    /// for an extension that is not understood here.
    Critical,
    /// The key the token names is not one for the algorithm it is signed
    /// with, by its kind, its `alg` or its `use`, or is an RSA key shorter
    /// than the rules take ([`Rules::fewest_rsa_bits`](crate::Rules::fewest_rsa_bits)).
    UnfitKey,
    /// The token was issued by someone else.
    WrongIssuer,
    /// The token was issued for someone else.
    WrongAudience,
    /// The token was issued for another sign-in than the one it was asked
    /// for in: its nonce is another.
    WrongNonce,
    /// The token says the user signed in longer ago than is accepted.
    StaleSignIn,
    /// A claim of the token does not match the pattern it is held to, or a
    /// hash it carries is not that of what it names.
    WrongClaim {
        /// The claim, by the name it was given a pattern under, or `at_hash`
        /// or `c_hash`.
        what: String,
    },
}

/// Which of a token's times is not accepted, beside
/// [`TokenError::OutsideTolerance`].
///
/// They are asked in this order: what it lacks or does not write as a
/// time, then its expiry, its `nbf`, its `iat`, and last how its times
/// stand to each other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Timing {
    /// Its expiry, with the leeway, is past.
    Expired,
    /// It is not valid yet: its `nbf` is ahead, past the leeway.
    NotYet,
    /// It was issued ahead of this clock, past the leeway.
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

/// What the token is, after "it": a sentence's end.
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

impl TokenError {
    /// The kind of the refusal, in `snake_case`: the name it has in every
    /// language, whatever its message is worded as.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Malformed { .. } => "malformed",
            Self::WrongSignature => "wrong_signature",
            Self::OutsideTolerance { .. } => "outside_tolerance",
            Self::UnusableKey => "unusable_key",
            Self::UnknownKey => "unknown_key",
            Self::Algorithm => "algorithm",
            Self::Critical => "critical",
            Self::UnfitKey => "unfit_key",
            Self::WrongIssuer => "wrong_issuer",
            Self::WrongAudience => "wrong_audience",
            Self::WrongNonce => "wrong_nonce",
            Self::StaleSignIn => "stale_sign_in",
            Self::WrongClaim { .. } => "wrong_claim",
        }
    }
}

impl TokenError {
    fn message(&self) -> Message<'_> {
        match self {
            Self::Malformed { what } => messages::refused_malformed(what),
            Self::WrongSignature => messages::refused_wrong_signature(),
            Self::OutsideTolerance { timing } => messages::refused_outside_tolerance(timing),
            Self::UnusableKey => messages::refused_unusable_key(),
            Self::UnknownKey => messages::refused_unknown_key(),
            Self::Algorithm => messages::refused_algorithm(),
            Self::Critical => messages::refused_critical(),
            Self::UnfitKey => messages::refused_unfit_key(),
            Self::WrongIssuer => messages::refused_wrong_issuer(),
            Self::WrongAudience => messages::refused_wrong_audience(),
            Self::WrongNonce => messages::refused_wrong_nonce(),
            Self::StaleSignIn => messages::refused_stale_sign_in(),
            Self::WrongClaim { what } => messages::refused_wrong_claim(what),
        }
    }
}

lunarlight_said::says!(TokenError);

impl std::error::Error for TokenError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refusal_says_what_is_wrong_and_names_no_value() {
        let malformed = TokenError::Malformed {
            what: "id_token".to_owned(),
        };
        assert_eq!(malformed.to_string(), "the id_token is not in its form");
        assert_eq!(malformed.kind(), "malformed");
        let late = TokenError::OutsideTolerance {
            timing: Timing::Expired,
        };
        assert_eq!(
            late.to_string(),
            "the token's time is not accepted: it has expired"
        );
        assert_eq!(late.kind(), "outside_tolerance");
        let claim = TokenError::WrongClaim {
            what: "repository".to_owned(),
        };
        assert_eq!(
            claim.to_string(),
            "the token carries no accepted value of the claim repository"
        );
        assert_eq!(TokenError::WrongNonce.kind(), "wrong_nonce");
    }

    #[test]
    fn every_timing_has_a_name_and_ends_a_sentence() {
        let names: Vec<_> = Timing::ALL.iter().map(|timing| timing.name()).collect();
        assert_eq!(
            names,
            [
                "expired",
                "not_yet",
                "issued_ahead",
                "backward",
                "too_long",
                "no_expiry",
                "no_issue",
                "not_whole"
            ]
        );
        assert_eq!(Timing::NotYet.to_string(), "is not valid yet");
    }
}
