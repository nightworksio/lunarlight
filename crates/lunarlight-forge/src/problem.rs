//! A request that cannot be written, or a forge's answer that cannot be
//! read, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::{Error, Kind};

/// What it means that the caller's own input was refused: nothing was
/// asked of the forge.
const UNASKED: &str = "Nothing was asked of the forge.";

/// What it means that the forge was asked and its answer refused.
const REFUSED: &str = "Nothing the forge answered was used.";

impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = match self.reason() {
            Kind::BadUrl | Kind::BadRepository | Kind::BadName | Kind::Empty => (
                "The forge, the repository or what was asked of it is not written as the forge reads it.",
                UNASKED,
                "Name the API by its HTTPS URL, the repository as `owner/name` or a GitLab project's full path, and give each title, branch and tag.",
            ),
            Kind::Unsupported => (
                "The forge's API cannot do what was asked.",
                UNASKED,
                "Ask it another way the forge takes, such as without labels by name on Forgejo or without a draft on GitLab.",
            ),
            Kind::Unauthorized | Kind::Forbidden => (
                "The forge refuses the token, or what it may do.",
                REFUSED,
                "Give a token that may read or write the repository, with the scopes the forge asks for.",
            ),
            Kind::RateLimited => (
                "The forge's rate limit was reached.",
                REFUSED,
                "Wait until it resets, then ask again; with a token the limit is higher.",
            ),
            Kind::Elsewhere => (
                "The forge led to a page outside the API it was asked of.",
                REFUSED,
                "Name the API at the address the forge writes its own links with.",
            ),
            Kind::Unanswered(_) => (
                "The forge did not answer.",
                "The request may or may not have reached it.",
                "Check that the forge can be reached from here, then try again.",
            ),
            _ => (
                "The forge's answer cannot be read.",
                REFUSED,
                "Try again later, and report the forge if it answers the same.",
            ),
        };
        Problem::new(code, what, means, todo).with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lunarlight_http::UnansweredKind;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        FORGE = "ACME-8" { status: 502, title: "Forge", docs: "Look at the forge." }
    }

    #[test]
    fn each_kind_says_what_it_means_and_what_to_do() {
        for (kind, what) in [
            (Kind::BadRepository, "The forge, the repository"),
            (Kind::Unsupported, "The forge's API cannot"),
            (Kind::Forbidden, "The forge refuses the token"),
            (Kind::RateLimited, "The forge's rate limit"),
            (Kind::Elsewhere, "The forge led to a page"),
            (
                Kind::Unanswered(UnansweredKind::TimedOut),
                "The forge did not answer",
            ),
            (Kind::Malformed, "The forge's answer cannot be read"),
        ] {
            let error = Error::answered(kind, 500, None);
            let problem = error.explain(FORGE);
            assert_eq!(problem.code(), FORGE);
            assert!(problem.what().starts_with(what), "{kind:?}");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
    }
}
