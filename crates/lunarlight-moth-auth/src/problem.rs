//! A refusal, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::refused::AuthRefusal;

/// What it means that a request was refused for whoever sent it: nothing
/// it asked for was done.
const UNDONE: &str = "The request was not acted on.";

/// What it means that a sign-in was not taken: the person is not signed
/// in.
const SIGNED_OUT: &str = "The person is not signed in.";

/// What it means that a refusal is the application's own fault: nothing
/// was done, and sending the request again changes nothing until it is
/// mended.
const FAULTED: &str = "The request was not acted on: the fault is the application's.";

/// Each refusal says what was refused and what to do, in words a person
/// can act on; its own sentence is the detail, which names no reason of
/// the component that refused it.
impl Explain for AuthRefusal {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = match self {
            Self::NoBearer => (
                "The request carries no bearer token.",
                UNDONE,
                "Send the request with a bearer token in its Authorization.",
            ),
            Self::Bearer { .. } => (
                "The request's bearer token was refused.",
                UNDONE,
                "Send the request with an unexpired token the application issued for it.",
            ),
            Self::NoSession => (
                "The request carries no session.",
                SIGNED_OUT,
                "Sign in, and send the request again.",
            ),
            Self::SessionIdle => (
                "The session was left unused for too long.",
                SIGNED_OUT,
                "Sign in again, and send the request again.",
            ),
            Self::SessionExpired => (
                "The session is older than it is kept.",
                SIGNED_OUT,
                "Sign in again, and send the request again.",
            ),
            Self::CrossOrigin => (
                "The request was sent from another site.",
                UNDONE,
                "Send the request from the application's own pages.",
            ),
            Self::CsrfToken => (
                "The request lacks its form's token.",
                UNDONE,
                "Load the form again, and send it from there.",
            ),
            Self::NoFlow => (
                "No sign-in was begun in this browser that this answers.",
                SIGNED_OUT,
                "Begin the sign-in again, in the browser that finishes it.",
            ),
            Self::FlowExpired => (
                "The sign-in was begun too long ago.",
                SIGNED_OUT,
                "Begin the sign-in again, and finish it sooner.",
            ),
            Self::State | Self::Callback { .. } => (
                "The answer the browser came back with cannot be taken.",
                SIGNED_OUT,
                "Begin the sign-in again.",
            ),
            Self::Denied { .. } => (
                "The provider did not sign the person in.",
                SIGNED_OUT,
                "Begin the sign-in again, and allow it at the provider.",
            ),
            Self::Exchange { .. } | Self::Unreachable | Self::NoIdToken => (
                "The provider gave no answer that signs the person in.",
                SIGNED_OUT,
                "Try again later; if it goes on, tell whoever runs the application.",
            ),
            Self::IdToken { .. } => (
                "The provider's answer was refused.",
                SIGNED_OUT,
                "Begin the sign-in again; if it goes on, tell whoever runs the application.",
            ),
            Self::Passkey { .. } => (
                "The passkey's answer was refused.",
                SIGNED_OUT,
                "Try again with a passkey registered for this application.",
            ),
            Self::Store { .. } | Self::Unrandom => (
                "The application could not reach what it keeps sessions in.",
                UNDONE,
                "Try again later.",
            ),
            Self::Setting { .. } => (
                "The application is not set up to answer this.",
                FAULTED,
                "Report it to whoever runs the application.",
            ),
        };
        Problem::new(code, what, means, todo).with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use http::StatusCode;

    use super::*;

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
            assert_eq!(
                explained.detail(),
                Some(refusal.to_string().as_str()),
                "{}",
                refusal.kind()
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
}
