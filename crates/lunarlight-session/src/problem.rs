//! A request refused, or a session not made, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::{Error, Kind};

/// What it means that a request is refused: nothing it asks for is done.
const REFUSED: &str = "Nothing the request asked for was done.";

/// What it means that the caller's own input was refused.
const UNMADE: &str = "No session was begun, found or checked.";

impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = match self.reason() {
            Kind::CrossOrigin => (
                "Another site's page sent the request.",
                REFUSED,
                "Send it again from the application's own page.",
            ),
            Kind::FormToken => (
                "The request does not carry its form's token.",
                REFUSED,
                "Reload the page and send the form again.",
            ),
            Kind::BadKey => (
                "A session's kept key is not written as one.",
                UNMADE,
                "Keep it as `sha256:` and the 64 lowercase hex digits of the id's SHA-256.",
            ),
            Kind::BadOrigin => (
                "An origin the application names as its own is not one.",
                UNMADE,
                "Name each origin as a browser does, such as `https://notes.example`.",
            ),
            Kind::Unrandom => (
                "No random bytes could be drawn.",
                UNMADE,
                "Check that the host has a source of random bytes; no id is made from a weaker one.",
            ),
        };
        Problem::new(code, what, means, todo).with_detail(&self.to_string())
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
            let means = if kind.refused() { REFUSED } else { UNMADE };
            assert_eq!(problem.means(), means, "{kind:?}");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
    }
}
