//! A refusal, explained.

use lunarlight_problem::{Code, Explain, Problem};

#[cfg(feature = "oauth")]
use crate::access::AccessRefused;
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
        Problem::saying(code, &what, &means, &todo).with_detail(&self.to_string())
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
}
