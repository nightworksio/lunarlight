//! A request refused, or a session not made, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::{Error, Kind, messages};

impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let (what, todo) = match self.reason() {
            Kind::CrossOrigin => (
                messages::explained_cross_origin_what(),
                messages::explained_cross_origin_todo(),
            ),
            Kind::FormToken => (
                messages::explained_form_token_what(),
                messages::explained_form_token_todo(),
            ),
            Kind::BadKey => (
                messages::explained_bad_key_what(),
                messages::explained_bad_key_todo(),
            ),
            Kind::BadOrigin => (
                messages::explained_bad_origin_what(),
                messages::explained_bad_origin_todo(),
            ),
            Kind::Unrandom => (
                lunarlight_said::explained::unrandom(),
                messages::explained_unrandom_todo(),
            ),
        };
        let means = if self.reason().refused() {
            messages::explained_refused()
        } else {
            messages::explained_unmade()
        };
        Problem::saying(code, &what, &means, &todo).detailed(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::KINDS;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        SESSION = "ACME-5" { status: 403, title: "Session", docs: "Sign in again." }
    }

    #[test]
    fn each_kind_says_what_it_means_and_what_to_do() {
        let said = [
            "Another site's page",
            "The request does not carry",
            "A session's kept key",
            "An origin the application",
            "No random bytes",
        ];
        for (kind, what) in KINDS.into_iter().zip(said) {
            let error = Error::new(kind);
            let problem = error.explain(SESSION);
            assert_eq!(problem.code(), SESSION);
            assert!(problem.what().starts_with(what), "{kind:?}");
            let means = if kind.refused() {
                "Nothing the request asked for was done."
            } else {
                "No session was begun, found or checked."
            };
            assert_eq!(problem.means(), means, "{kind:?}");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
            let said = problem.said().unwrap();
            let id = |part| format!("session.explained.{}.{part}", kind.name());
            // Missing random bytes are said as every crate says them.
            let what = match kind {
                Kind::Unrandom => "said.explained.unrandom".to_owned(),
                _ => id("what"),
            };
            assert_eq!(said.what().id(), what);
            assert_eq!(said.todo().id(), id("todo"));
        }
    }
}
