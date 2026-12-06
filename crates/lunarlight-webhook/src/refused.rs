//! Why a delivery is refused.

use std::fmt;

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
    /// the scheme writes a key: a setting to correct.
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
mod tests {
    use super::*;

    #[test]
    fn every_refusal_has_a_kind_of_its_own_and_says_why() {
        let what = || "x-signature".to_owned();
        let all = [
            (
                Refused::Missing { what: what() },
                "missing",
                "no x-signature",
            ),
            (
                Refused::Repeated { what: what() },
                "repeated",
                "x-signature more than once",
            ),
            (
                Refused::Malformed { what: what() },
                "malformed",
                "x-signature is not in its form",
            ),
            (
                Refused::WrongSignature,
                "wrong_signature",
                "no key verifies",
            ),
            (Refused::OutsideTolerance, "outside_tolerance", "clock"),
            (Refused::Replayed, "replayed", "accepted before"),
            (Refused::Unidentified, "unidentified", "which delivery"),
            (
                Refused::Unkept {
                    reason: SeenError::new("full"),
                },
                "unkept",
                "kept: full",
            ),
            (Refused::NoKey, "no_key", "no key"),
            (Refused::UnusableKey, "unusable_key", "writes its keys"),
            (Refused::UnknownKey, "unknown_key", "not known here"),
            (Refused::Unaddressed, "unaddressed", "address"),
            (Refused::Algorithm, "algorithm", "algorithm"),
            (Refused::WrongIssuer, "wrong_issuer", "issued by"),
            (Refused::WrongAudience, "wrong_audience", "issued for"),
            (Refused::WrongAccount, "wrong_account", "another account"),
            (Refused::WrongNonce, "wrong_nonce", "another sign-in"),
            (Refused::StaleSignIn, "stale_sign_in", "longer ago"),
            (
                Refused::WrongClaim {
                    what: "repository".to_owned(),
                },
                "wrong_claim",
                "of the claim repository",
            ),
        ];
        for (refused, kind, said) in all {
            assert_eq!(refused.kind(), kind);
            let message = refused.to_string();
            assert!(message.contains(said), "{kind} says: {message}");
        }
    }

    #[test]
    fn a_credential_the_store_quotes_is_printed_nowhere() {
        let password = "hunter2-of-the-store";
        for said in [
            format!("could not connect to postgres://seen:{password}@db.example:5432/webhooks"),
            format!("connection refused: host=db.example user=seen password={password}"),
        ] {
            let refused = Refused::Unkept {
                reason: SeenError::new(said),
            };
            for shown in [refused.to_string(), format!("{refused:?}")] {
                assert!(!shown.contains(password), "{shown}");
                assert!(shown.contains("db.example"), "the rest is kept: {shown}");
            }
            assert_eq!(refused.kind(), "unkept");
            if let Refused::Unkept { reason } = refused {
                assert_eq!(reason.kind(), "unkept");
            }
        }
    }
}
