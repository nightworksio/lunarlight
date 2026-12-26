//! A refusal, accounts that did not answer and a notice that was not
//! sent, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::account::Unkept;
use crate::notice::Unsent;
use crate::refused::SignInRefusal;

/// Each refusal says what was refused and what to do, in words a person
/// can act on, as [`SignInRefusal::explanation`] gives them; its sentence is
/// the detail, with its component's reason beside it, withheld as every
/// problem's detail is.
impl Explain for SignInRefusal {
    fn explain(&self, code: Code) -> Problem {
        let [what, means, todo] = self.explanation();
        let detail = self
            .cause()
            .map_or_else(|| self.to_string(), |cause| format!("{self} ({cause})"));
        Problem::new(code, what, means, todo).with_detail(&detail)
    }
}

/// Accounts that did not answer are the application's to mend where it
/// keeps them: a password's work did nothing it could not do whole.
impl Explain for Unkept {
    fn explain(&self, code: Code) -> Problem {
        let said = [
            "The application's accounts did not answer.",
            "Nobody was signed in, and no account was made or changed.",
            "Mend what the accounts are kept in, and send the request again.",
        ];
        Problem::of(code, said, self)
    }
}

/// A notice that was not sent is the application's to mend where it
/// sends: no answer of a password's work says it happened.
impl Explain for Unsent {
    fn explain(&self, code: Code) -> Problem {
        let said = [
            "A notice was not sent to its address.",
            "Whoever it was for has no link to follow, and the answer was the same as if it were sent.",
            "Mend what the application sends with, and have the person ask again.",
        ];
        Problem::of(code, said, self)
    }
}

#[cfg(test)]
mod tests {
    use http::StatusCode;

    use super::*;
    use crate::refused::said::{FAULTED, SIGNED_OUT, UNDONE};

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        REFUSED = "ACME-1" { status: 401, title: "Refused", docs: "See the detail." }
    }

    #[test]
    fn each_refusal_explains_itself_with_its_own_sentence_as_the_detail() {
        for refusal in crate::refused::tests::every() {
            let explained = refusal.explain(REFUSED);
            assert_eq!(explained.code(), REFUSED);
            assert_ne!(explained.what(), "");
            assert_ne!(explained.todo(), "");
            let detail = match refusal.cause() {
                Some(cause) => format!("{refusal} ({cause})"),
                None => refusal.to_string(),
            };
            let kind = refusal.kind();
            assert_eq!(explained.detail(), Some(detail.as_str()), "{kind}");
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
            SignInRefusal::NoSession,
            SignInRefusal::SessionIdle,
            SignInRefusal::SessionExpired,
            SignInRefusal::NoFlow,
        ] {
            assert_eq!(refusal.explain(REFUSED).means(), SIGNED_OUT);
        }
        assert_eq!(SignInRefusal::CrossOrigin.explain(REFUSED).means(), UNDONE);
        assert!(
            SignInRefusal::Passkey {
                reason: lunarlight_webauthn::Kind::Signature
            }
            .explain(REFUSED)
            .what()
            .starts_with("The passkey's")
        );
    }

    #[test]
    fn a_store_that_did_not_answer_and_no_random_bytes_are_each_their_own() {
        let store = SignInRefusal::Store {
            failed: lunarlight_store::FailedKind::Unavailable,
        };
        assert_eq!(
            store.explain(REFUSED).what(),
            "The application could not reach the store it keeps sign-ins in."
        );
        assert_eq!(
            SignInRefusal::Unrandom.explain(REFUSED).what(),
            "The application could not draw a random value."
        );
        assert_eq!(
            SignInRefusal::Unrandom.explain(REFUSED).todo(),
            "Try again later."
        );
    }

    #[test]
    fn accounts_that_did_not_answer_and_a_notice_not_sent_explain_themselves() {
        let unkept = Unkept.explain(REFUSED);
        assert_eq!(unkept.what(), "The application's accounts did not answer.");
        assert_eq!(
            unkept.means(),
            "Nobody was signed in, and no account was made or changed."
        );
        assert_eq!(
            unkept.todo(),
            "Mend what the accounts are kept in, and send the request again."
        );
        assert_eq!(unkept.detail(), Some("the accounts did not answer"));
        let unsent = Unsent.explain(REFUSED);
        assert_eq!(unsent.what(), "A notice was not sent to its address.");
        assert_eq!(
            unsent.means(),
            "Whoever it was for has no link to follow, and the answer was the same as if it were sent."
        );
        assert_eq!(
            unsent.todo(),
            "Mend what the application sends with, and have the person ask again."
        );
        assert_eq!(unsent.detail(), Some("the notice was not sent"));
    }
}
