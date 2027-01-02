//! A document, a delivery or an answer that was refused, explained.

use lunarlight_problem::{Code, Explain, Problem};
use lunarlight_said::Sentence;

use crate::{DeliveryError, Error, Kind, messages};

impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = match self.reason() {
            Kind::Signature
            | Kind::Misdirected
            | Kind::Algorithm
            | Kind::Digest(_)
            | Kind::Forged
            | Kind::Keyless
            | Kind::Impersonated => unsigned(),
            Kind::BadResource | Kind::BadId => (
                messages::explained_unaddressed_what(),
                messages::explained_unaddressed_means(),
                messages::explained_unaddressed_todo(),
            ),
            Kind::Status | Kind::NotActivityJson => (
                messages::explained_unanswered_what(),
                messages::explained_unread(),
                messages::explained_unanswered_todo(),
            ),
            _ => (
                messages::explained_unreadable_what(),
                messages::explained_unread(),
                messages::explained_unreadable_todo(),
            ),
        };
        Problem::saying(code, &what, &means, &todo).detailed(self)
    }
}

/// A signature refused by itself is explained as the delivery it refuses is:
/// its scheme's own sentence is the detail.
impl Explain for DeliveryError {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = unsigned();
        Problem::saying(code, &what, &means, &todo).detailed(self)
    }
}

/// What a delivery that is not signed as its sender's says happened, what it
/// means and what to do.
const fn unsigned() -> (Sentence<'static>, Sentence<'static>, Sentence<'static>) {
    (
        messages::explained_unsigned_what(),
        messages::explained_undelivered(),
        messages::explained_unsigned_todo(),
    )
}

#[cfg(test)]
mod tests {
    use lunarlight_said::Says as _;
    use lunarlight_signature::cavage::CheckError;

    use super::*;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        FEDERATION = "ACME-9" { status: 403, title: "Federation", docs: "Look at the delivery." }
    }

    #[test]
    fn each_refusal_explains_itself_under_the_caller_s_code() {
        for (error, starts) in [
            (Error::from(CheckError::Stale), "The delivery"),
            (Error::from(Kind::BadId), "An address"),
            (Error::answered(404), "The server"),
            (Error::from(Kind::Repeated), "The document"),
        ] {
            let problem = error.explain(FEDERATION);
            assert!(problem.what().starts_with(starts), "{}", problem.what());
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
            assert!(problem.said().is_some(), "{error}");
            assert_eq!(
                problem.detail_said().map(lunarlight_said::Said::json),
                Some(error.said().json())
            );
        }
    }

    #[test]
    fn a_signature_s_refusal_explains_itself_as_the_delivery_it_refuses() {
        let error = Error::from(CheckError::Stale);
        let refusal = error.signature().unwrap();
        let problem = refusal.explain(FEDERATION);
        let delivery = error.explain(FEDERATION);
        assert_eq!(problem.code(), FEDERATION);
        assert_eq!(
            [problem.what(), problem.means(), problem.todo()],
            [delivery.what(), delivery.means(), delivery.todo()]
        );
        assert_eq!(problem.detail(), Some(refusal.to_string().as_str()));
        assert_eq!(problem.detail_said(), Some(&refusal.said()));
    }
}
