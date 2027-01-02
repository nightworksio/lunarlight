//! A refused token, explained to whoever runs the program that read it.

use lunarlight_problem::{Code, Explain, Problem};
use lunarlight_said::Sentence;

use crate::messages;
use crate::refused::{Timing, TokenError};

/// Every refusal is one sentence to whoever presented the token. What was
/// wrong with it, and what to correct, would help whoever forged one, so
/// both are the detail, which is for the log and the operator and in no
/// answer.
impl Explain for TokenError {
    fn explain(&self, code: Code) -> Problem {
        let what = messages::explained_refused_what();
        let means = messages::explained_refused_means();
        let todo = messages::explained_refused_todo_presenter();
        let detail = messages::detail_refused(self, &correction(self)).into_owned();
        Problem::saying(code, &what, &means, &todo).detailed(&detail)
    }
}

/// What whoever runs the program corrects where a token is refused.
const fn correction(refused: &TokenError) -> Sentence<'static> {
    match refused {
        TokenError::UnusableKey | TokenError::UnknownKey => messages::explained_refused_todo_key(),
        TokenError::OutsideTolerance {
            timing: Timing::Expired | Timing::NotYet | Timing::IssuedAhead,
        } => messages::explained_refused_todo_clock(),
        TokenError::OutsideTolerance { .. } => messages::explained_refused_todo_timing(),
        TokenError::Critical => messages::explained_refused_todo_critical(),
        TokenError::UnfitKey => messages::explained_refused_todo_unfit_key(),
        TokenError::StaleSignIn | TokenError::WrongNonce => {
            messages::explained_refused_todo_sign_in()
        }
        TokenError::WrongClaim { .. } => messages::explained_refused_todo_claim(),
        TokenError::Malformed { .. }
        | TokenError::WrongSignature
        | TokenError::Algorithm
        | TokenError::WrongIssuer
        | TokenError::WrongAudience => messages::explained_refused_todo_rules(),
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
            (TokenError::UnusableKey, "Fetch the issuer's keys again"),
            (TokenError::UnknownKey, "Fetch the issuer's keys again"),
            (
                TokenError::OutsideTolerance {
                    timing: Timing::Expired,
                },
                "clock",
            ),
            (
                TokenError::OutsideTolerance {
                    timing: Timing::NotYet,
                },
                "clock",
            ),
            (
                TokenError::OutsideTolerance {
                    timing: Timing::IssuedAhead,
                },
                "clock",
            ),
            (
                TokenError::OutsideTolerance {
                    timing: Timing::NoExpiry,
                },
                "whole seconds",
            ),
            (TokenError::Critical, "critical extensions"),
            (TokenError::UnfitKey, "as long as the rules take"),
            (TokenError::StaleSignIn, "sign in again"),
            (TokenError::WrongNonce, "sign in again"),
            (
                TokenError::WrongClaim {
                    what: "sub".to_owned(),
                },
                "patterns",
            ),
            (
                TokenError::Malformed {
                    what: "id_token".to_owned(),
                },
                "the rules the token is held to",
            ),
            (TokenError::WrongSignature, "the rules the token is held to"),
            (TokenError::Algorithm, "the rules the token is held to"),
            (TokenError::WrongIssuer, "the rules the token is held to"),
            (TokenError::WrongAudience, "the rules the token is held to"),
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
