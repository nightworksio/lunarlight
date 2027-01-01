//! A request that cannot be written, or a registry's answer that cannot be
//! read, explained.

use lunarlight_http::{Credential, ServiceAnswer};
use lunarlight_problem::{Code, Explain, Problem};

use crate::{Error, Kind, messages};

impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let unasked = ServiceAnswer::explained_unasked();
        let refused = ServiceAnswer::explained_unused();
        let (what, means, todo) = match self.reason() {
            Kind::BadUrl | Kind::BadName | Kind::BadNamespace => (
                messages::explained_written_what(),
                unasked,
                messages::explained_written_todo(),
            ),
            // A token is refused as every component refuses a credential.
            Kind::BadToken => Credential::explained(),
            Kind::Unsupported => (
                messages::explained_unsupported_what(),
                unasked,
                messages::explained_unsupported_todo(),
            ),
            Kind::NoAgent => (
                messages::explained_no_agent_what(),
                unasked,
                messages::explained_no_agent_todo(),
            ),
            Kind::Unauthorized | Kind::Forbidden | Kind::NoToken => (
                messages::explained_credential_what(),
                refused,
                messages::explained_credential_todo(),
            ),
            Kind::RateLimited => ServiceAnswer::explained_waiting(),
            Kind::TooLong | Kind::TooMany => (
                messages::explained_too_much_what(),
                refused,
                messages::explained_too_much_todo(),
            ),
            Kind::Unanswered(_) => ServiceAnswer::explained_unanswered(),
            _ => ServiceAnswer::explained_unread(),
        };
        Problem::saying(code, &what, &means, &todo).detailed(self)
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_http::UnansweredKind;
    use lunarlight_said::{Said, Says};

    use super::*;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        REGISTRY = "ACME-9" { status: 502, title: "Registry", docs: "Look at the registry." }
    }

    #[test]
    fn each_kind_says_what_it_means_and_what_to_do() {
        let (unasked, refused) = (
            "Nothing was asked of the service.",
            "Nothing the service answered was used.",
        );
        let credential = Credential::EXPLAINED.1;
        let unanswered = "The request may or may not have reached it.";
        for (kind, what, means) in [
            (
                Kind::BadName,
                "The registry, the package or the namespace",
                unasked,
            ),
            (
                Kind::BadToken,
                "A credential could not be carried",
                credential,
            ),
            (Kind::Unsupported, "The registry cannot do", unasked),
            (Kind::NoAgent, "crates.io refuses", unasked),
            (
                Kind::NoToken,
                "The registry refuses the credential",
                refused,
            ),
            (
                Kind::RateLimited,
                "The service asks to be left alone",
                refused,
            ),
            (Kind::TooMany, "The registry answered more", refused),
            (
                Kind::Unanswered(UnansweredKind::TimedOut),
                "The service did not answer",
                unanswered,
            ),
            (
                Kind::Malformed,
                "The service's answer cannot be read",
                refused,
            ),
        ] {
            let error = Error::new(kind);
            let problem = error.explain(REGISTRY);
            assert_eq!(problem.code(), REGISTRY);
            assert!(problem.what().starts_with(what), "{kind:?}");
            assert_eq!(problem.means(), means, "{kind:?}");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
            assert_eq!(
                problem.detail_said().map(Said::json),
                Some(Says::said(&error).json())
            );
            assert!(problem.said().is_some(), "{kind:?}");
        }
    }
}
