//! Connections that could not be set up, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::error::BuildError;

/// What it means that there are no connections.
const MEANS: &str = "No connection can be made until this is put right.";

impl Explain for BuildError {
    fn explain(&self, code: Code) -> Problem {
        let (what, todo) = match self {
            Self::Unchecked => (
                "The policy leaves names unchecked, and they can be checked here.",
                "Use the standard policy, or allow internal addresses if this is for your own services.",
            ),
            Self::Proxied => (
                "The proxy cannot be used while connections are kept out of internal addresses.",
                "Take the proxy out, or allow internal addresses and have the proxy refuse them.",
            ),
            Self::Roots { .. } => (
                "The certificate authorities could not be read.",
                "Check that the file holds certificates in PEM.",
            ),
            Self::Identity { .. } => (
                "The client's certificate or its key could not be read.",
                "Check that the chain holds certificates and the key a private key, each in PEM.",
            ),
            Self::Proxy { .. } => (
                "The proxy could not be used.",
                "Check that the proxy's URL is an http URL with a host.",
            ),
            Self::Unmade { .. } => (
                "The connections could not be set up.",
                "Check the policy's TLS settings.",
            ),
        };
        Problem::new(code, what, MEANS, todo).with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        UNMADE = "ACME-1" { status: 500, title: "No connections", docs: "Check the settings." }
    }

    #[test]
    fn each_error_says_what_to_do() {
        let reason = || "it is empty".to_owned();
        for error in [
            BuildError::Unchecked,
            BuildError::Proxied,
            BuildError::Roots {
                origin: "ca.pem".to_owned(),
                reason: reason(),
            },
            BuildError::Identity { reason: reason() },
            BuildError::Proxy { reason: reason() },
            BuildError::Unmade { reason: reason() },
        ] {
            let problem = error.explain(UNMADE);
            assert_eq!(problem.code(), UNMADE);
            assert_eq!(
                problem.means(),
                "No connection can be made until this is put right."
            );
            assert!(problem.what().ends_with('.'), "{error}");
            assert!(problem.todo().ends_with('.'), "{error}");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
    }
}
