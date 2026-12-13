//! A reference that cannot be read, or a registry that cannot be read from
//! or pushed to, explained.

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
            Kind::Empty
            | Kind::TooLong
            | Kind::BadRegistry
            | Kind::BadRepository
            | Kind::BadTag
            | Kind::BadDigest
            | Kind::UnsupportedAlgorithm
            | Kind::BadPlatform
            | Kind::BadUrl => (
                "The image, the registry or the platform is not written as a registry reads it.",
                UNASKED,
                "Write it as `registry/repository:tag@sha256:…`, the registry as a URL of its origin, and the platform as `os/architecture`.",
            ),
            Kind::BadCredentials => (
                "The credential cannot be sent as HTTP Basic.",
                UNASKED,
                "Give a username without a `:`, and a username and a password without control characters.",
            ),
            Kind::Unauthorized | Kind::UntrustedRealm => (
                "The registry asks for a credential this cannot give.",
                REFUSED,
                "Give a username and token that may read or push the repository, and name the registry's token service where it is at another origin.",
            ),
            Kind::NoCredentials => (
                "The registry asks for a username and a password, and none were given.",
                REFUSED,
                "Give the registry credentials that may read or push the repository.",
            ),
            Kind::Redirected | Kind::Elsewhere => (
                "The registry leads to an origin it was not given.",
                REFUSED,
                "Name that origin for the registry where it is the registry's own storage.",
            ),
            Kind::WrongDigest | Kind::WrongSize => (
                "The registry answered content other than what was asked for.",
                REFUSED,
                "Check the digest asked for, and report the registry if it is right.",
            ),
            Kind::NoPlatform => (
                "The image is not built for the platform asked for.",
                REFUSED,
                "Choose a platform the image is built for, or an image built for it.",
            ),
            Kind::TooMany => (
                "The registry lists more tags or repositories than are read.",
                REFUSED,
                "Raise the limit on tags or repositories, or name another repository.",
            ),
            Kind::Unanswered(_) => (
                "The registry did not answer.",
                "The request may or may not have reached it.",
                "Check that the registry can be reached from here, then try again.",
            ),
            _ => (
                "The registry's answer cannot be read.",
                REFUSED,
                "Try again later, and report the registry if it answers the same.",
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
        OCI = "ACME-7" { status: 502, title: "Registry", docs: "Look at the registry." }
    }

    #[test]
    fn each_kind_says_what_it_means_and_what_to_do() {
        for (kind, what) in [
            (Kind::BadTag, "The image, the registry"),
            (Kind::Unauthorized, "The registry asks for a credential"),
            (Kind::BadCredentials, "The credential cannot be sent"),
            (Kind::NoCredentials, "The registry asks for a username"),
            (Kind::Redirected, "The registry leads to an origin"),
            (Kind::WrongDigest, "The registry answered content other"),
            (Kind::NoPlatform, "The image is not built"),
            (
                Kind::TooMany,
                "The registry lists more tags or repositories",
            ),
            (
                Kind::Unanswered(UnansweredKind::TimedOut),
                "The registry did not answer",
            ),
            (Kind::Malformed, "The registry's answer cannot be read"),
        ] {
            let error = Error::answered(kind, 500);
            let problem = error.explain(OCI);
            assert_eq!(problem.code(), OCI);
            assert!(problem.what().starts_with(what), "{kind:?}");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
    }
}
