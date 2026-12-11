//! A request that cannot be written, or a registry's answer that cannot be
//! read, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::{Error, Kind};

/// What it means that the caller's own input was refused: nothing was
/// asked of the registry.
const UNASKED: &str = "Nothing was asked of the registry.";

/// What it means that the registry was asked and its answer refused.
const REFUSED: &str = "Nothing the registry answered was used.";

impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = match self.reason() {
            Kind::BadUrl | Kind::BadName | Kind::BadNamespace => (
                "The registry, the package or the namespace is not written as the registry reads it.",
                UNASKED,
                "Name the API by its HTTPS URL, and the package or the namespace as the registry writes it, such as `vendor/name` on Packagist or `@scope` on npm.",
            ),
            Kind::BadToken => (
                "The token cannot be sent as the registry takes it.",
                UNASKED,
                "Give the token as the registry issued it, with no control character such as a line break, and for a bearer token no space at either end and nothing beyond ASCII.",
            ),
            Kind::Unsupported => (
                "The registry cannot do what was asked of it.",
                UNASKED,
                "Ask it another way it takes: a token where it takes one and with the account where it wants one, a namespace where it lists one, and development versions of Packagist alone.",
            ),
            Kind::NoAgent => (
                "crates.io refuses a request that does not say who sends it.",
                UNASKED,
                "Name the program and how to reach whoever runs it, such as `my-bot (help@my-bot.example)`.",
            ),
            Kind::Unauthorized | Kind::Forbidden | Kind::NoToken => (
                "The registry refuses the credential, or what it may read.",
                REFUSED,
                "Give a token, and its account where the registry wants one, that may read the package.",
            ),
            Kind::RateLimited => (
                "The registry's rate limit was reached.",
                REFUSED,
                "Wait until it resets, then ask again.",
            ),
            Kind::Elsewhere => (
                "The registry led to a page outside the API it was asked of.",
                REFUSED,
                "Name the API at the address the registry writes its own links with.",
            ),
            Kind::TooLong | Kind::TooMany => (
                "The registry answered more than is read.",
                REFUSED,
                "Raise the limits, if a package or a namespace that large is expected.",
            ),
            Kind::Unanswered(_) => (
                "The registry did not answer.",
                "The request may or may not have reached it.",
                "Check that the registry can be reached from here, then try again.",
            ),
            _ => (
                "The registry's answer cannot be read.",
                REFUSED,
                "Check that the API is the registry's, then try again later.",
            ),
        };
        Problem::new(code, what, means, todo).with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_http::UnansweredKind;

    use super::*;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        REGISTRY = "ACME-9" { status: 502, title: "Registry", docs: "Look at the registry." }
    }

    #[test]
    fn each_kind_says_what_it_means_and_what_to_do() {
        for (kind, what) in [
            (Kind::BadName, "The registry, the package or the namespace"),
            (Kind::BadToken, "The token cannot be sent"),
            (Kind::Unsupported, "The registry cannot do"),
            (Kind::NoAgent, "crates.io refuses"),
            (Kind::NoToken, "The registry refuses the credential"),
            (Kind::RateLimited, "The registry's rate limit"),
            (Kind::Elsewhere, "The registry led to a page outside"),
            (Kind::TooMany, "The registry answered more"),
            (
                Kind::Unanswered(UnansweredKind::TimedOut),
                "The registry did not answer",
            ),
            (Kind::Malformed, "The registry's answer cannot be read"),
        ] {
            let error = Error::new(kind);
            let problem = error.explain(REGISTRY);
            assert_eq!(problem.code(), REGISTRY);
            assert!(problem.what().starts_with(what), "{kind:?}");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
    }
}
