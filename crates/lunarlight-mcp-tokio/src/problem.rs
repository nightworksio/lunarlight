//! Why a server was not served, or not to its end, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::ServeError;

/// What the operating system said is the error's source, for the program's
/// log, and is not in the problem: the detail is the error's own sentence.
impl Explain for ServeError {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = match self {
            Self::Taken => (
                "The program serves a client on its standard streams already.",
                "No second client is served, and the first is served on.",
                "Serve one client on the standard streams, and another over streams of its own.",
            ),
            Self::Signal(_) => (
                "The program cannot listen for the signals that stop it.",
                "No client is served, as the program could not be stopped in good order.",
                "Run the program where it may handle its own signals.",
            ),
            Self::Input(_) => (
                "The client's messages could not be read.",
                "The client is served no further.",
                "Start the program with its standard input open, and look in its log for what the system said.",
            ),
            Self::Output(_) => (
                "The client could not be answered.",
                "The client is served no further, and may not have had its last answers.",
                "Start the program with its standard output open, and look in its log for what the system said.",
            ),
        };
        Problem::new(code, what, means, todo).with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use std::io;

    use super::*;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        SERVE = "ACME-6" { status: 500, title: "Not served", docs: "Start it again." }
    }

    #[test]
    fn each_side_that_failed_says_what_became_of_the_client() {
        let why = || io::Error::other("why");
        for (error, what, means, todo) in [
            (
                ServeError::Taken,
                "The program serves a client",
                "No second client",
                "Serve one client",
            ),
            (
                ServeError::Signal(why()),
                "The program cannot listen",
                "No client is served",
                "Run the program where",
            ),
            (
                ServeError::Input(why()),
                "The client's messages",
                "The client is served no further.",
                "Start the program with its standard input",
            ),
            (
                ServeError::Output(why()),
                "The client could not be answered.",
                "The client is served no further, and",
                "Start the program with its standard output",
            ),
        ] {
            let problem = error.explain(SERVE);
            assert_eq!(problem.code(), SERVE);
            assert!(problem.what().starts_with(what), "{error:?}");
            assert!(problem.means().starts_with(means), "{error:?}");
            assert!(problem.todo().starts_with(todo), "{error:?}");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
    }
}
