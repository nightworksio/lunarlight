//! A delivery that was refused, explained.

use lunarlight_moth::Refusal;
use lunarlight_problem::{Code, Explain, Problem};

use crate::refused::Unverified;

/// It explains itself as the refusal it is answered with: one sentence to
/// whoever sent the delivery, and why it was refused in the detail alone,
/// which is for the log and the operator.
impl Explain for Unverified {
    fn explain(&self, code: Code) -> Problem {
        Refusal::from(self.clone()).explain(code)
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_webhook::VerifyError;

    use super::*;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        REFUSED = "ACME-1" { status: 403, title: "Refused", docs: "See the detail." }
    }

    #[test]
    fn a_refused_delivery_says_why_in_its_detail_alone() {
        let refused = VerifyError::WrongSignature;
        let problem = Unverified::from(refused.clone()).explain(REFUSED);
        assert_eq!(problem.code(), REFUSED);
        let said = [problem.what(), problem.means(), problem.todo()];
        assert_eq!(
            said,
            [
                "A webhook delivery was refused.",
                "The request was not acted on.",
                "If the vendor sent it, have whoever runs the application check the webhook's keys and its store of deliveries.",
            ]
        );
        assert!(problem.said().is_some());
        let why = refused.to_string();
        assert!(problem.detail().is_some_and(|detail| detail.contains(&why)));
        assert!(said.iter().all(|sentence| !sentence.contains(&why)));
    }
}
