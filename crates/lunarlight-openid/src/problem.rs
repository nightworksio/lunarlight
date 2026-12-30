//! A refused token, explained to whoever runs the program that read it.

use lunarlight_problem::{Code, Explain, Problem};
use lunarlight_said::Sentence;

use crate::messages;
use crate::refused::{Refused, Timing};

/// Every refusal is one sentence to whoever presented the token. What was
/// wrong with it, and what to correct, would help whoever forged one, so
/// both are the detail, which is for the log and the operator and in no
/// answer.
impl Explain for Refused {
    fn explain(&self, code: Code) -> Problem {
        let what = messages::explained_refused_what();
        let means = messages::explained_refused_means();
        let todo = messages::explained_refused_todo_presenter();
        let detail = messages::detail_refused(self, &correction(self)).into_owned();
        Problem::saying(code, &what, &means, &todo).detailed(&detail)
    }
}

/// What whoever runs the program corrects where a token is refused.
const fn correction(refused: &Refused) -> Sentence<'static> {
    match refused {
        Refused::UnusableKey | Refused::UnknownKey => messages::explained_refused_todo_key(),
        Refused::OutsideTolerance {
            timing: Timing::Expired | Timing::NotYet | Timing::IssuedAhead,
        } => messages::explained_refused_todo_clock(),
        Refused::OutsideTolerance { .. } => messages::explained_refused_todo_timing(),
        Refused::Critical => messages::explained_refused_todo_critical(),
        Refused::UnfitKey => messages::explained_refused_todo_unfit_key(),
        Refused::StaleSignIn | Refused::WrongNonce => messages::explained_refused_todo_sign_in(),
        Refused::WrongClaim { .. } => messages::explained_refused_todo_claim(),
        Refused::Malformed { .. }
        | Refused::WrongSignature
        | Refused::Algorithm
        | Refused::WrongIssuer
        | Refused::WrongAudience => messages::explained_refused_todo_rules(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        REFUSED = "ACME-1" { status: 401, title: "Refused", docs: "Check the rules." }
    }

    #[test]
    fn a_refusal_is_one_sentence_and_what_to_correct_its_detail() {
        let all = [
            (Refused::UnusableKey, "Fetch the issuer's keys again"),
            (Refused::UnknownKey, "Fetch the issuer's keys again"),
            (
                Refused::OutsideTolerance {
                    timing: Timing::Expired,
                },
                "clock",
            ),
            (
                Refused::OutsideTolerance {
                    timing: Timing::NotYet,
                },
                "clock",
            ),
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
            (Refused::StaleSignIn, "sign in again"),
            (Refused::WrongNonce, "sign in again"),
            (
                Refused::WrongClaim {
                    what: "sub".to_owned(),
                },
                "patterns",
            ),
            (
                Refused::Malformed {
                    what: "id_token".to_owned(),
                },
                "the rules the token is held to",
            ),
            (Refused::WrongSignature, "the rules the token is held to"),
            (Refused::Algorithm, "the rules the token is held to"),
            (Refused::WrongIssuer, "the rules the token is held to"),
            (Refused::WrongAudience, "the rules the token is held to"),
        ];
        for (refused, said) in all {
            let problem = refused.explain(REFUSED);
            let detail = problem.detail().unwrap();
            assert!(detail.starts_with(&format!("{refused}: ")), "{detail}");
            assert!(detail.contains(said), "{detail}");
            assert_eq!(problem.what(), "A signed token was refused.");
            assert_eq!(problem.means(), "Nobody was signed in by it.");
            assert_eq!(
                problem.todo(),
                "If the issuer did issue it, have whoever runs the program read its log."
            );
        }
    }
}
