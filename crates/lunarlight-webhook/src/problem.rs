//! A refused delivery, explained to whoever runs the endpoint.

use lunarlight_problem::{Code, Explain, Problem};

use crate::refused::Refused;

/// It is for the log and the operator, and not for the answer to the
/// delivery: what it says to correct would help whoever forged one.
impl Explain for Refused {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self {
            Self::NoKey | Self::UnusableKey | Self::UnknownKey => {
                "Copy the key from the vendor's settings again, as it is written there."
            }
            Self::Unaddressed => "Verify it with the address the vendor was given.",
            Self::OutsideTolerance => "Check that the clock of this machine is right.",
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
            todo,
        )
        .with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::seen::SeenError;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        REFUSED = "ACME-1" { status: 401, title: "Refused", docs: "Check the key." }
    }

    #[test]
    fn a_refusal_says_what_to_correct() {
        let what = || "x-signature".to_owned();
        let all = [
            (Refused::NoKey, "Copy the key"),
            (Refused::Unaddressed, "address"),
            (Refused::OutsideTolerance, "clock"),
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
            assert!(problem.todo().contains(said), "{problem:?}");
            assert_eq!(problem.detail(), Some(refused.to_string().as_str()));
        }
    }
}
