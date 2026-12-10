//! A client that could not be built, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::error::BuildError;

/// What it means that there is no client.
const MEANS: &str = "Nothing can be sent until this is put right.";

impl Explain for BuildError {
    fn explain(&self, code: Code) -> Problem {
        let (what, todo) = match self {
            Self::Unchecked => (
                "The policy leaves names unchecked, and they can be checked here.",
                "Use the standard policy, or allow internal addresses if this is for your own services.",
            ),
            Self::Proxied => (
                "The proxy cannot be used while requests are kept out of internal addresses.",
                "Take the proxy out, or allow internal addresses and have the proxy refuse them.",
            ),
            Self::Proxy { .. } => (
                "The proxy could not be used.",
                "Give a user and a password to an https proxy alone, or take them out of the http one's URL.",
            ),
            Self::Roots { .. } => (
                "The certificate authorities could not be read.",
                "Check that the file holds certificates in PEM.",
            ),
            Self::Identity { .. } => (
                "The client's certificate or its key could not be read.",
                "Check that the chain holds certificates and the key a private key, each in PEM.",
            ),
            Self::Client { .. } => (
                "The HTTP client could not be built.",
                "Check the address of the proxy.",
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
        UNBUILT = "ACME-1" { status: 500, title: "No client", docs: "Check the settings." }
    }

    #[test]
    fn each_error_says_what_to_do() {
        let reason = "it is empty".to_owned();
        let roots = BuildError::Roots {
            origin: "ca.pem".to_owned(),
            reason: reason.clone(),
        };
        for (error, what, todo) in [
            (
                BuildError::Unchecked,
                "The policy leaves names unchecked, and they can be checked here.",
                "Use the standard policy, or allow internal addresses if this is for your own services.",
            ),
            (
                BuildError::Proxied,
                "The proxy cannot be used while requests are kept out of internal addresses.",
                "Take the proxy out, or allow internal addresses and have the proxy refuse them.",
            ),
            (
                roots,
                "The certificate authorities could not be read.",
                "Check that the file holds certificates in PEM.",
            ),
            (
                BuildError::Identity {
                    reason: reason.clone(),
                },
                "The client's certificate or its key could not be read.",
                "Check that the chain holds certificates and the key a private key, each in PEM.",
            ),
            (
                BuildError::Client { reason },
                "The HTTP client could not be built.",
                "Check the address of the proxy.",
            ),
        ] {
            let problem = error.explain(UNBUILT);
            assert_eq!(problem.code(), UNBUILT);
            assert_eq!(problem.what(), what);
            assert_eq!(
                problem.means(),
                "Nothing can be sent until this is put right."
            );
            assert_eq!(problem.todo(), todo);
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
    }
}
