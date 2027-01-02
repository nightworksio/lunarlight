//! A refused delivery, explained to whoever runs the endpoint; a store of
//! accepted deliveries that did not answer; and a delivery that could not be
//! signed, explained to whoever sends it.

use lunarlight_problem::{Code, Explain, Problem};
use lunarlight_said::Sentence;

use crate::messages;
use crate::refused::{Timing, VerifyError};
use crate::seen::SeenError;

/// Every refusal is one sentence to whoever sent the delivery. What was wrong
/// with it, and what to correct, would help whoever forged one, so both are the
/// detail, which is for the log and the operator and in no answer.
impl Explain for VerifyError {
    fn explain(&self, code: Code) -> Problem {
        let what = messages::explained_refused_what();
        let means = messages::explained_refused_means();
        let todo = messages::explained_refused_todo_sender();
        let detail = messages::detail_refused(self, &correction(self)).into_owned();
        Problem::saying(code, &what, &means, &todo).detailed(&detail)
    }
}

/// What whoever runs the endpoint corrects where a delivery is refused.
const fn correction(refused: &VerifyError) -> Sentence<'static> {
    match refused {
        VerifyError::NoKey | VerifyError::UnusableKey => messages::explained_refused_todo_key(),
        VerifyError::UnknownKey => messages::explained_refused_todo_unknown_key(),
        VerifyError::Unaddressed => messages::explained_refused_todo_unaddressed(),
        VerifyError::OutsideTolerance {
            timing: Timing::Expired | Timing::NotYet | Timing::IssuedAhead,
        } => messages::explained_refused_todo_clock(),
        VerifyError::OutsideTolerance { .. } => messages::explained_refused_todo_timing(),
        VerifyError::Critical => messages::explained_refused_todo_critical(),
        VerifyError::UnfitKey => messages::explained_refused_todo_unfit_key(),
        VerifyError::Unkept { .. } => messages::explained_refused_todo_store(),
        VerifyError::StaleSignIn => messages::explained_refused_todo_sign_in(),
        VerifyError::WrongClaim { .. } => messages::explained_refused_todo_claim(),
        VerifyError::Replayed | VerifyError::Unidentified => {
            messages::explained_refused_todo_again()
        }
        VerifyError::Missing { .. }
        | VerifyError::Repeated { .. }
        | VerifyError::Malformed { .. }
        | VerifyError::WrongSignature
        | VerifyError::Algorithm
        | VerifyError::WrongIssuer
        | VerifyError::WrongAudience
        | VerifyError::WrongAccount
        | VerifyError::WrongNonce => messages::explained_refused_todo_vendor(),
    }
}

/// What was seen is not known, so the delivery is held back rather than
/// acted on twice; the store's own words are withheld as they were made.
impl Explain for SeenError {
    fn explain(&self, code: Code) -> Problem {
        Problem::saying(
            code,
            &messages::explained_seen_what(),
            &messages::explained_seen_means(),
            &messages::explained_seen_todo(),
        )
        .detailed(self)
    }
}

/// A delivery that cannot be signed is not sent, since its receiver would
/// refuse it; what to correct is the sender's, and follows from what the
/// scheme signs.
#[cfg(feature = "sign")]
impl Explain for crate::sign::SignError {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self {
            Self::Presented => messages::explained_unsigned_todo_presented(),
            Self::WrongKey | Self::UnusableKey => messages::explained_unsigned_todo_key(),
            Self::Unaddressed => messages::explained_unsigned_todo_unaddressed(),
            Self::NoId => messages::explained_unsigned_todo_no_id(),
            Self::NoKeyId => messages::explained_unsigned_todo_no_key_id(),
            Self::Time => messages::explained_unsigned_todo_time(),
            Self::Encoding | Self::Label => messages::explained_unsigned_todo_scheme(),
            Self::Unwritable => messages::explained_unsigned_todo_unwritable(),
        };
        let what = messages::explained_unsigned_what();
        let means = messages::explained_unsigned_means();
        Problem::saying(code, &what, &means, &todo).detailed(self)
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
            (VerifyError::NoKey, "Copy the key"),
            (VerifyError::UnknownKey, "endorsed for the channel"),
            (VerifyError::UnknownKey, "copy the key"),
            (VerifyError::Unaddressed, "address"),
            (
                VerifyError::OutsideTolerance {
                    timing: Timing::IssuedAhead,
                },
                "clock",
            ),
            (
                VerifyError::OutsideTolerance {
                    timing: Timing::NoExpiry,
                },
                "whole seconds",
            ),
            (VerifyError::Critical, "critical extensions"),
            (VerifyError::UnfitKey, "as long as the rules take"),
            (
                VerifyError::Unkept {
                    reason: SeenError::new("full"),
                },
                "store",
            ),
            (VerifyError::Replayed, "Nothing"),
            (VerifyError::StaleSignIn, "sign in again"),
            (
                VerifyError::WrongClaim {
                    what: "sub".to_owned(),
                },
                "patterns",
            ),
            (VerifyError::WrongNonce, "active one"),
            (VerifyError::Missing { what: what() }, "active one"),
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
        use crate::sign::SignError;
        let key = "Give the key the scheme signs with, as its vendor writes it.";
        let carried = "Sign under a scheme whose signature a delivery can carry.";
        for (unsigned, todo) in [
            (
                SignError::Presented,
                "Send the vendor's token as it is: the scheme makes no signature.",
            ),
            (SignError::WrongKey, key),
            (SignError::UnusableKey, key),
            (
                SignError::Unaddressed,
                "Give the address the delivery is sent to.",
            ),
            (
                SignError::NoId,
                "Give the delivery an id that is not empty and holds no full stop.",
            ),
            (SignError::NoKeyId, "Give the key the id it is known by."),
            (
                SignError::Time,
                "Check that the clock of this machine is right.",
            ),
            (SignError::Encoding, carried),
            (SignError::Label, carried),
            (
                SignError::Unwritable,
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
