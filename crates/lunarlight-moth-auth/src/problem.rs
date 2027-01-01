//! A refusal, explained.

use lunarlight_problem::{Code, Explain, Problem};

#[cfg(feature = "oauth")]
use crate::access::AccessRefused;
use crate::app::AdmitError;
use crate::messages;
use crate::refused::AuthRefusal;

/// Each refusal says what the engine says of it: what was refused and what
/// to do, in words a person can act on, its sentence and its component's
/// reason the detail.
impl Explain for AuthRefusal {
    fn explain(&self, code: Code) -> Problem {
        self.0.explain(code)
    }
}

/// Why an access token does not let a request past, as it is answered with
/// no code: the same three sentences, the detail its own.
#[cfg(feature = "oauth")]
impl Explain for AccessRefused {
    fn explain(&self, code: Code) -> Problem {
        let [what, means, todo] = self.sentences();
        Problem::saying(code, &what, &means, &todo).detailed(self)
    }
}

/// A second way of admitting a credential is the application's own code to
/// take out.
impl Explain for AdmitError {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self {
            Self::Bearers => messages::explained_admit_bearers_todo(),
            Self::Sessions => messages::explained_admit_sessions_todo(),
        };
        Problem::saying(
            code,
            &messages::explained_admit_what(),
            &messages::explained_admit_means(),
            &todo,
        )
        .detailed(self)
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_signin::SignInRefusal;

    use super::*;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        REFUSED = "ACME-1" { status: 401, title: "Refused", docs: "See the detail." }
    }

    #[test]
    fn a_refusal_explains_itself_as_the_engine_s_does() {
        let refused = SignInRefusal::Setting {
            what: "session's cookie",
        };
        let explained = AuthRefusal(refused.clone()).explain(REFUSED);
        assert_eq!(explained.code(), REFUSED);
        assert_eq!(explained.what(), refused.explanation()[0]);
        assert_eq!(
            explained.detail(),
            Some(
                "the application's setting of the session's cookie cannot be used (session's cookie)"
            )
        );
    }

    #[cfg(feature = "oauth")]
    #[test]
    fn a_refused_access_token_says_what_to_send() {
        let explained = AccessRefused::Unread.explain(REFUSED);
        assert_eq!(explained.code(), REFUSED);
        assert_eq!(explained.what(), AccessRefused::Unread.explanation()[0]);
        assert_eq!(
            explained.detail(),
            Some("the request's credentials cannot be read")
        );
        let said = explained.said().unwrap();
        assert_eq!(said.means().id(), "moth_auth.access.undone");
        assert_eq!(said.todo().id(), "moth_auth.access.explained.unread.todo");
    }

    #[test]
    fn a_second_way_of_admitting_says_which_call_to_keep() {
        for (error, kind, todo) in [
            (
                AdmitError::Bearers,
                "bearers",
                "Keep one call, of `bearers` or of `bearers_outliving_resets`.",
            ),
            (
                AdmitError::Sessions,
                "sessions",
                "Keep one call, of `sessions` or of `irrevocable_sessions`.",
            ),
        ] {
            assert_eq!(error.kind(), kind);
            let problem = error.explain(REFUSED);
            assert_eq!(problem.code(), REFUSED);
            assert_eq!(
                [problem.what(), problem.means(), problem.todo()],
                [
                    "The application is told twice how to admit one kind of credential.",
                    "The second way is refused, as it would undo what the first one holds a credential to.",
                    todo,
                ]
            );
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
            let said = problem.detail_said().map(lunarlight_said::Said::id);
            assert_eq!(said, Some(format!("moth_auth.admit.{kind}").as_str()));
        }
    }
}
