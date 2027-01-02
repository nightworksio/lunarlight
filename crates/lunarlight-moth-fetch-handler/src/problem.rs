//! Why a build failed, why a port is not there and why no client was made of
//! one, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::Told;
#[cfg(any(test, all(target_family = "wasm", target_os = "unknown")))]
use crate::unbound::{PortError, UnboundPort};

/// What it says is the application's own, and so is what to do about it.
impl Explain for Told {
    fn explain(&self, code: Code) -> Problem {
        Problem::new(
            code,
            "The application could not be built.",
            "It answers no request until a build of it succeeds.",
            "Mend what the detail says; the next event builds it again.",
        )
        .with_detail(self.why())
    }
}

#[cfg(any(test, all(target_family = "wasm", target_os = "unknown")))]
impl Explain for UnboundPort {
    fn explain(&self, code: Code) -> Problem {
        Problem::new(
            code,
            "The application asks for a port that was not handed in.",
            "What the application does through it cannot be done.",
            "Hand the port the detail names in, in the JavaScript that starts the application.",
        )
        .with_detail(&self.to_string())
    }
}

/// What the policy asks that the port cannot keep is explained as
/// `lunarlight-egress` explains it.
#[cfg(any(test, all(target_family = "wasm", target_os = "unknown")))]
impl Explain for PortError {
    fn explain(&self, code: Code) -> Problem {
        match self {
            Self::Unbound(unbound) => unbound.explain(code),
            Self::Unkept(unkept) => unkept.explain(code),
        }
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_egress::HostedError;

    use super::*;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        HOST = "ACME-9" { status: 500, title: "Not built", docs: "Hand the ports in." }
    }

    #[test]
    fn what_keeps_an_application_from_its_ports_says_what_to_do() {
        for (problem, what, means, todo) in [
            (
                Told::new("the metadata is unread").explain(HOST),
                "The application could not be built.",
                "It answers no request until a build of it succeeds.",
                "Mend what the detail says; the next event builds it again.",
            ),
            (
                UnboundPort::named("fetch").explain(HOST),
                "The application asks for a port that was not handed in.",
                "What the application does through it cannot be done.",
                "Hand the port the detail names in, in the JavaScript that starts the application.",
            ),
        ] {
            assert_eq!(problem.code(), HOST);
            assert_eq!(
                (problem.what(), problem.means(), problem.todo()),
                (what, means, todo)
            );
            assert!(problem.detail().is_some(), "{what}");
        }
    }

    #[test]
    fn a_client_that_was_not_made_is_explained_as_its_reason_is() {
        let unbound = UnboundPort::named("fetch");
        assert_eq!(
            PortError::from(unbound.clone()).explain(HOST),
            unbound.explain(HOST)
        );
        assert_eq!(
            PortError::from(HostedError::Pins).explain(HOST),
            HostedError::Pins.explain(HOST)
        );
    }
}
