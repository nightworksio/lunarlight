//! A refused delivery, explained to whoever runs the endpoint; a store of
//! accepted deliveries that did not answer; and a delivery that could not be
//! signed, explained to whoever sends it.

use lunarlight_problem::{Code, Explain, Problem};

use crate::refused::{Refused, Timing};
use crate::seen::SeenError;

/// Every refusal is one sentence to whoever sent the delivery. What was wrong
/// with it, and what to correct, would help whoever forged one, so both are the
/// detail, which is for the log and the operator and in no answer.
impl Explain for Refused {
    fn explain(&self, code: Code) -> Problem {
        let correct = match self {
            Self::NoKey | Self::UnusableKey => {
                "Copy the key from the vendor's settings again, as it is written there."
            }
            Self::UnknownKey => {
                "Fetch the issuer's keys again, not more than once in a while, and keep those endorsed for the channel where its keys name channels, as the Bot Framework's do; or copy the key from the vendor's settings again, as it is written there."
            }
            Self::Unaddressed => "Verify it with the address the vendor was given.",
            Self::OutsideTolerance {
                timing: Timing::Expired | Timing::NotYet | Timing::IssuedAhead,
            } => "Check that the clock of this machine is right.",
            Self::OutsideTolerance { .. } => {
                "If the issuer did issue it, have it write each time as whole seconds from 1970, an expiry after the time it issues, and no longer a lifetime than is accepted."
            }
            Self::Critical => {
                "If the issuer did issue it, have it sign without critical extensions: none is understood here."
            }
            Self::UnfitKey => {
                "Check that the issuer's keys say what each is for, and that its RSA keys are as long as the rules take."
            }
            Self::Unkept { .. } => "Check the store the accepted deliveries are kept in.",
            Self::StaleSignIn => "Have the user sign in again.",
            Self::WrongClaim { .. } => {
                "If the issuer did issue it, check the patterns its claims are held to."
            }
            Self::Replayed | Self::Unidentified => {
                "Nothing, unless the vendor says it sent this delivery once."
            }
            Self::Missing { .. }
            | Self::Repeated { .. }
            | Self::Malformed { .. }
            | Self::WrongSignature
            | Self::Algorithm
            | Self::WrongIssuer
            | Self::WrongAudience
            | Self::WrongAccount
            | Self::WrongNonce => {
                "If the vendor did send it, check that its key is the active one and that the body is verified before anything parses it."
            }
        };
        Problem::new(
            code,
            "A webhook delivery was refused.",
            "It was not acted on.",
            "If the vendor sent it, have whoever runs the endpoint read its log.",
        )
        .with_detail(&format!("{self}: {correct}"))
    }
}

/// What was seen is not known, so the delivery is held back rather than
/// acted on twice; the store's own words are withheld as they were made.
impl Explain for SeenError {
    fn explain(&self, code: Code) -> Problem {
        Problem::new(
            code,
            "The store of accepted deliveries did not answer.",
            "Whether the delivery was seen before is not known, so it was not acted on.",
            "Check the store the accepted deliveries are kept in.",
        )
        .with_detail(&self.to_string())
    }
}

/// A delivery that cannot be signed is not sent, since its receiver would
/// refuse it; what to correct is the sender's, and follows from what the
/// scheme signs.
#[cfg(feature = "sign")]
impl Explain for crate::sign::Unsigned {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self {
            Self::Presented => "Send the vendor's token as it is: the scheme makes no signature.",
            Self::WrongKey | Self::UnusableKey => {
                "Give the key the scheme signs with, as its vendor writes it."
            }
            Self::Unaddressed => "Give the address the delivery is sent to.",
            Self::NoId => "Give the delivery an id that is not empty and holds no full stop.",
            Self::NoKeyId => "Give the key the id it is known by.",
            Self::Time => "Check that the clock of this machine is right.",
            Self::Encoding | Self::Label => {
                "Sign under a scheme whose signature a delivery can carry."
            }
            Self::Unwritable => {
                "Give an id, a key's id and a scheme in ASCII, with no line break or other control character, and no space or tab at either end."
            }
        };
        Problem::new(
            code,
            "A webhook delivery could not be signed.",
            "Nothing was sent, as a delivery without its signature would be refused.",
            todo,
        )
        .with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        REFUSED = "ACME-1" { status: 401, title: "Refused", docs: "Check the key." }
    }

    #[test]
    fn a_refusal_is_one_sentence_and_what_to_correct_its_detail() {
        let what = || "x-signature".to_owned();
        let all = [
            (Refused::NoKey, "Copy the key"),
            (Refused::UnknownKey, "endorsed for the channel"),
            (Refused::UnknownKey, "copy the key"),
            (Refused::Unaddressed, "address"),
            (
                Refused::OutsideTolerance {
                    timing: Timing::IssuedAhead,
                },
                "clock",
            ),
            (
                Refused::OutsideTolerance {
                    timing: Timing::NoExpiry,
                },
                "whole seconds",
            ),
            (Refused::Critical, "critical extensions"),
            (Refused::UnfitKey, "as long as the rules take"),
            (
                Refused::Unkept {
                    reason: SeenError::new("full"),
                },
                "store",
            ),
            (Refused::Replayed, "Nothing"),
            (Refused::StaleSignIn, "sign in again"),
            (
                Refused::WrongClaim {
                    what: "sub".to_owned(),
                },
                "patterns",
            ),
            (Refused::WrongNonce, "active one"),
            (Refused::Missing { what: what() }, "active one"),
        ];
        for (refused, said) in all {
            let problem = refused.explain(REFUSED);
            let detail = problem.detail().unwrap();
            assert!(detail.starts_with(&format!("{refused}: ")), "{detail}");
            assert!(detail.contains(said), "{detail}");
            assert_eq!(problem.what(), "A webhook delivery was refused.");
            assert_eq!(problem.means(), "It was not acted on.");
            assert_eq!(
                problem.todo(),
                "If the vendor sent it, have whoever runs the endpoint read its log."
            );
        }
    }

    #[test]
    fn a_store_that_did_not_answer_holds_the_delivery_back() {
        let unkept = SeenError::new("full");
        let problem = unkept.explain(REFUSED);
        assert_eq!(problem.code(), REFUSED);
        assert_eq!(
            problem.what(),
            "The store of accepted deliveries did not answer."
        );
        assert_eq!(
            problem.means(),
            "Whether the delivery was seen before is not known, so it was not acted on."
        );
        assert_eq!(
            problem.todo(),
            "Check the store the accepted deliveries are kept in."
        );
        assert_eq!(problem.detail(), Some(unkept.to_string().as_str()));
    }

    #[cfg(feature = "sign")]
    #[test]
    fn a_delivery_that_cannot_be_signed_says_what_the_scheme_signs() {
        use crate::sign::Unsigned;
        let key = "Give the key the scheme signs with, as its vendor writes it.";
        let carried = "Sign under a scheme whose signature a delivery can carry.";
        for (unsigned, todo) in [
            (
                Unsigned::Presented,
                "Send the vendor's token as it is: the scheme makes no signature.",
            ),
            (Unsigned::WrongKey, key),
            (Unsigned::UnusableKey, key),
            (
                Unsigned::Unaddressed,
                "Give the address the delivery is sent to.",
            ),
            (
                Unsigned::NoId,
                "Give the delivery an id that is not empty and holds no full stop.",
            ),
            (Unsigned::NoKeyId, "Give the key the id it is known by."),
            (
                Unsigned::Time,
                "Check that the clock of this machine is right.",
            ),
            (Unsigned::Encoding, carried),
            (Unsigned::Label, carried),
            (
                Unsigned::Unwritable,
                "Give an id, a key's id and a scheme in ASCII, with no line break or other control character, and no space or tab at either end.",
            ),
        ] {
            let problem = unsigned.explain(REFUSED);
            assert_eq!(problem.code(), REFUSED);
            assert_eq!(problem.what(), "A webhook delivery could not be signed.");
            assert_eq!(
                problem.means(),
                "Nothing was sent, as a delivery without its signature would be refused."
            );
            assert_eq!(problem.todo(), todo, "{unsigned:?}");
            assert_eq!(problem.detail(), Some(unsigned.to_string().as_str()));
        }
    }
}
