//! A refusal, explained.

use lunarlight_moth::FeatureRefusal;
use lunarlight_problem::{Code, Explain, Problem};

use crate::refused::AuthRefusal;

/// Each refusal says what was refused and what to do, in words a person
/// can act on, as [`AuthRefusal::explanation`] gives them; its sentence is
/// the detail, with its component's reason beside it, withheld as every
/// problem's detail is.
impl Explain for AuthRefusal {
    fn explain(&self, code: Code) -> Problem {
        FeatureRefusal::from(self.clone()).explain(code)
    }
}

#[cfg(test)]
mod tests {
    use http::StatusCode;

    use super::*;
    use crate::refused::{FAULTED, SIGNED_OUT, UNDONE};

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        REFUSED = "ACME-1" { status: 401, title: "Refused", docs: "See the detail." }
    }

    #[test]
    fn each_refusal_explains_itself_with_its_own_sentence_as_the_detail() {
        for refusal in crate::refused::tests::every() {
            let explained = refusal.explain(REFUSED);
            assert_eq!(explained.code(), REFUSED);
            assert!(!explained.what().is_empty());
            assert!(!explained.todo().is_empty());
            let detail = match refusal.cause() {
                Some(cause) => format!("{refusal} ({cause})"),
                None => refusal.to_string(),
            };
            assert_eq!(
                explained.detail(),
                Some(detail.as_str()),
                "{}",
                refusal.kind()
            );
            assert_eq!(
                [explained.what(), explained.means(), explained.todo()],
                refusal.explanation()
            );
            let means = explained.means();
            if refusal.status() == StatusCode::INTERNAL_SERVER_ERROR {
                assert_eq!(means, FAULTED);
            } else {
                assert!(means == UNDONE || means == SIGNED_OUT, "{}", refusal.kind());
            }
        }
    }

    #[test]
    fn a_session_refusal_says_the_person_is_signed_out() {
        for refusal in [
            AuthRefusal::NoSession,
            AuthRefusal::SessionIdle,
            AuthRefusal::SessionExpired,
            AuthRefusal::NoFlow,
        ] {
            assert_eq!(refusal.explain(REFUSED).means(), SIGNED_OUT);
        }
        assert_eq!(AuthRefusal::CrossOrigin.explain(REFUSED).means(), UNDONE);
        assert!(
            AuthRefusal::Passkey {
                reason: lunarlight_webauthn::Kind::Signature
            }
            .explain(REFUSED)
            .what()
            .starts_with("The passkey's")
        );
    }

    #[test]
    fn a_store_that_did_not_answer_and_no_random_bytes_are_each_their_own() {
        let store = AuthRefusal::Store {
            failed: lunarlight_store::FailedKind::Unavailable,
        };
        assert_eq!(
            store.explain(REFUSED).what(),
            "The application could not reach the store it keeps sign-ins in."
        );
        assert_eq!(
            AuthRefusal::Unrandom.explain(REFUSED).what(),
            "The application could not draw a random value."
        );
        assert_eq!(
            AuthRefusal::Unrandom.explain(REFUSED).todo(),
            "Try again later."
        );
    }
}
