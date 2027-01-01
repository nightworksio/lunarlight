//! Why a native process did not serve, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::HostError;

/// What it means where the process does not serve.
const UNSERVED: &str = "The process does not serve, and answers no request.";

/// A database, a policy, a queue's claim and a start are each explained as
/// the crate the error is of explains it. What the operating system said of
/// a signal or an address is the error's source, for the program's log, and
/// is not in the problem; what a host says of a client's reach is in the
/// detail, as the host words it for whoever runs it.
impl Explain for HostError {
    fn explain(&self, code: Code) -> Problem {
        let (what, todo) = match self {
            #[cfg(feature = "host")]
            Self::Store(error) => return error.explain(code),
            #[cfg(feature = "host")]
            Self::Egress(error) => return error.explain(code),
            #[cfg(feature = "host")]
            Self::Visibility(error) => return error.explain(code),
            Self::Start(error) => return error.explain(code),
            Self::Signal(_) => (
                "The process cannot listen for the signals that stop it.",
                "Run it where a process may handle its own signals.",
            ),
            Self::Bind(_) => (
                "The address the process serves at cannot be listened on.",
                "Stop what listens there, or give the process an address of its own that it may open.",
            ),
            Self::Exposed(_) => (
                "A client could reach what the process keeps for its platform alone.",
                "Change what the detail names, and start the process again.",
            ),
        };
        Problem::new(code, what, UNSERVED, todo).with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use std::io;

    use super::*;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        HOST = "ACME-9" { status: 500, title: "Not served", docs: "Start it again." }
    }

    #[test]
    fn what_the_machine_refuses_says_what_to_do() {
        for (error, what, means, todo) in [
            (
                HostError::Signal(io::Error::other("why")),
                "The process cannot listen for the signals that stop it.",
                "The process does not serve, and answers no request.",
                "Run it where a process may handle its own signals.",
            ),
            (
                HostError::Bind(io::Error::other("why")),
                "The address the process serves at cannot be listened on.",
                "The process does not serve, and answers no request.",
                "Stop what listens there, or give the process an address of its own that it may open.",
            ),
            (
                HostError::Exposed("the prefix is open".into()),
                "A client could reach what the process keeps for its platform alone.",
                "The process does not serve, and answers no request.",
                "Change what the detail names, and start the process again.",
            ),
        ] {
            let problem = error.explain(HOST);
            assert_eq!(problem.code(), HOST);
            assert_eq!(
                (problem.what(), problem.means(), problem.todo()),
                (what, means, todo)
            );
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
    }

    #[test]
    fn a_start_that_failed_is_explained_as_moth_explains_it() {
        let start = || {
            let start = lunarlight_moth::App::new(())
                .starting("migrations", async {
                    Err::<(), _>(io::Error::other("why"))
                })
                .start(lunarlight_moth::Runs::nothing());
            // The step fails at once.
            lunarlight_testkit::answered(start).unwrap().unwrap_err()
        };
        assert_eq!(
            HostError::Start(start()).explain(HOST),
            start().explain(HOST)
        );
    }

    #[cfg(feature = "host")]
    #[test]
    fn what_a_host_opens_is_explained_as_its_crate_explains_it() {
        use lunarlight_egress_tokio::BuildError;
        use lunarlight_store::StoreError;

        use lunarlight_queue::NoVisibility;

        let store = || StoreError::unavailable("connection refused");
        assert_eq!(
            HostError::Store(store()).explain(HOST),
            store().explain(HOST)
        );
        assert_eq!(
            HostError::Egress(BuildError::Unchecked).explain(HOST),
            BuildError::Unchecked.explain(HOST)
        );
        assert_eq!(
            HostError::Visibility(NoVisibility).explain(HOST),
            NoVisibility.explain(HOST)
        );
    }
}
