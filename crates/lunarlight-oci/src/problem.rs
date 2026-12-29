//! A reference that cannot be read, or a registry that cannot be read from
//! or pushed to, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::{Error, Kind, messages};

impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        // Nothing was asked of the registry where the caller's own input was
        // refused, and nothing it answered was used where it was asked.
        let unasked = messages::explained_unasked();
        let refused = messages::explained_refused();
        let (what, means, todo) = match self.reason() {
            Kind::Empty
            | Kind::TooLong
            | Kind::BadRegistry
            | Kind::BadRepository
            | Kind::BadTag
            | Kind::BadDigest
            | Kind::UnsupportedAlgorithm
            | Kind::BadPlatform
            | Kind::BadUrl => (
                messages::explained_written_what(),
                unasked,
                messages::explained_written_todo(),
            ),
            Kind::BadCredentials => (
                messages::explained_credentials_what(),
                unasked,
                messages::explained_credentials_todo(),
            ),
            Kind::Unauthorized | Kind::UntrustedRealm => (
                messages::explained_unauthorized_what(),
                refused,
                messages::explained_unauthorized_todo(),
            ),
            Kind::NoCredentials => (
                messages::explained_no_credentials_what(),
                refused,
                messages::explained_no_credentials_todo(),
            ),
            Kind::Redirected | Kind::Elsewhere => (
                messages::explained_elsewhere_what(),
                refused,
                messages::explained_elsewhere_todo(),
            ),
            Kind::WrongDigest | Kind::WrongSize => (
                messages::explained_content_what(),
                refused,
                messages::explained_content_todo(),
            ),
            Kind::NoPlatform => (
                messages::explained_no_platform_what(),
                refused,
                messages::explained_no_platform_todo(),
            ),
            Kind::TooMany => (
                messages::explained_too_many_what(),
                refused,
                messages::explained_too_many_todo(),
            ),
            Kind::Unanswered(_) => (
                messages::explained_unanswered_what(),
                messages::explained_unanswered_means(),
                messages::explained_unanswered_todo(),
            ),
            _ => (
                messages::explained_unread_what(),
                refused,
                messages::explained_unread_todo(),
            ),
        };
        Problem::saying(code, &what, &means, &todo).detailed(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lunarlight_http::UnansweredKind;
    use lunarlight_said::{Said, Says as _};

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        OCI = "ACME-7" { status: 502, title: "Registry", docs: "Look at the registry." }
    }

    #[test]
    fn each_kind_says_what_it_means_and_what_to_do() {
        let unasked = "Nothing was asked of the registry.";
        let refused = "Nothing the registry answered was used.";
        let unanswered = "The request may or may not have reached it.";
        for (kind, what, means) in [
            (Kind::BadTag, "The image, the registry", unasked),
            (
                Kind::Unauthorized,
                "The registry asks for a credential",
                refused,
            ),
            (
                Kind::BadCredentials,
                "The credential cannot be sent",
                unasked,
            ),
            (
                Kind::NoCredentials,
                "The registry asks for a username",
                refused,
            ),
            (Kind::Redirected, "The registry leads to an origin", refused),
            (
                Kind::WrongDigest,
                "The registry answered content other",
                refused,
            ),
            (Kind::NoPlatform, "The image is not built", refused),
            (
                Kind::TooMany,
                "The registry lists more tags or repositories",
                refused,
            ),
            (
                Kind::Unanswered(UnansweredKind::TimedOut),
                "The registry did not answer",
                unanswered,
            ),
            (
                Kind::Malformed,
                "The registry's answer cannot be read",
                refused,
            ),
        ] {
            let error = Error::answered(kind, 500);
            let problem = error.explain(OCI);
            assert_eq!(problem.code(), OCI);
            assert!(problem.what().starts_with(what), "{kind:?}");
            assert_eq!(problem.means(), means, "{kind:?}");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
            assert_eq!(
                problem.detail_said().map(Said::json),
                Some(error.said().json())
            );
            assert!(problem.said().is_some(), "{kind:?}");
        }
    }
}
