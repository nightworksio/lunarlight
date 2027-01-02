//! TLS that could not be set up, and an adapter that could not be built for a
//! policy, explained.

use lunarlight_problem::{Code, Explain, Problem};

#[cfg(feature = "policy")]
use crate::error::BuildError;
use crate::messages;
use crate::tls::TlsError;

#[cfg(feature = "policy")]
impl Explain for BuildError {
    fn explain(&self, code: Code) -> Problem {
        let (what, todo) = match self {
            Self::Unchecked => (
                messages::explained_unchecked_what(),
                messages::explained_unchecked_todo(),
            ),
            Self::Proxied => (
                messages::explained_proxied_what(),
                messages::explained_proxied_todo(),
            ),
            Self::Proxy { .. } => (
                messages::explained_proxy_what(),
                messages::explained_proxy_todo(),
            ),
            Self::Roots { .. } => (
                messages::explained_roots_what(),
                messages::explained_roots_todo(),
            ),
            Self::Identity { .. } => (
                messages::explained_identity_what(),
                messages::explained_identity_todo(),
            ),
            Self::Unmade { .. } => (
                messages::explained_unmade_what(),
                messages::explained_unmade_todo(),
            ),
        };
        let means = messages::explained_means();
        Problem::saying(code, &what, &means, &todo).detailed(self)
    }
}

impl Explain for TlsError {
    fn explain(&self, code: Code) -> Problem {
        let (what, todo) = match self {
            Self::Roots { .. } => (
                messages::explained_roots_what(),
                messages::explained_roots_todo(),
            ),
            Self::Identity { .. } => (
                messages::explained_identity_what(),
                messages::explained_identity_todo(),
            ),
            Self::Certificate { .. } => (
                messages::explained_certificate_what(),
                messages::explained_certificate_todo(),
            ),
            Self::Unmade { .. } => (
                messages::explained_tls_what(),
                messages::explained_tls_todo(),
            ),
        };
        let means = messages::explained_means();
        Problem::saying(code, &what, &means, &todo).detailed(self)
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_said::{Said, Says as _};

    use super::*;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        UNBUILT = "ACME-1" { status: 500, title: "No client", docs: "Check the settings." }
    }

    #[cfg(feature = "policy")]
    #[test]
    fn each_error_says_what_to_do() {
        let reason = || "it is empty".to_owned();
        for (error, what) in [
            (
                BuildError::Unchecked,
                "The policy leaves names unchecked, and they can be checked here.",
            ),
            (
                BuildError::Proxied,
                "The proxy cannot be used while requests are kept out of internal addresses.",
            ),
            (
                BuildError::Proxy { reason: reason() },
                "The proxy could not be used.",
            ),
            (
                BuildError::Roots {
                    origin: "ca.pem".to_owned(),
                    reason: reason(),
                },
                "The certificate authorities could not be read.",
            ),
            (
                BuildError::Identity { reason: reason() },
                "The client's certificate or its key could not be read.",
            ),
            (
                BuildError::Unmade { reason: reason() },
                "The client could not be set up.",
            ),
        ] {
            let problem = error.explain(UNBUILT);
            assert_eq!(problem.code(), UNBUILT);
            assert_eq!(problem.what(), what);
            assert_eq!(
                problem.means(),
                "Nothing can be sent and no connection made until this is put right."
            );
            assert!(problem.todo().ends_with('.'), "{error}");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
            assert_eq!(
                problem.detail_said().map(Said::json),
                Some(error.said().json())
            );
            assert!(problem.said().is_some(), "{error}");
        }
    }

    #[test]
    fn tls_that_was_not_set_up_says_what_to_check() {
        let reason = || "it is empty".to_owned();
        for (error, what, todo) in [
            (
                TlsError::Roots {
                    origin: "ca.pem".to_owned(),
                    reason: reason(),
                },
                "The certificate authorities could not be read.",
                "Check that the file holds certificates in PEM.",
            ),
            (
                TlsError::Identity { reason: reason() },
                "The client's certificate or its key could not be read.",
                "Check that the chain holds certificates and the key a private key, each in PEM.",
            ),
            (
                TlsError::Certificate { reason: reason() },
                "The server's certificate or its key could not be read.",
                "Check that the chain holds certificates and the key is the private key of the first, each in PEM.",
            ),
            (
                TlsError::Unmade { reason: reason() },
                "TLS could not be set up.",
                "Check the certificate authorities and the certificates TLS is given, as the detail says.",
            ),
        ] {
            let problem = error.explain(UNBUILT);
            assert_eq!(problem.code(), UNBUILT);
            assert_eq!((problem.what(), problem.todo()), (what, todo));
            assert_eq!(
                problem.detail_said().map(Said::json),
                Some(error.said().json())
            );
        }
    }
}
