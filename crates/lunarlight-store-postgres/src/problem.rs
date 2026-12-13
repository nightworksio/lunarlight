//! The refusals of this adapter's own, explained. A store's errors are
//! explained by `lunarlight-store`'s `problem` feature.

use lunarlight_problem::{Code, Explain, Problem};

use crate::timeout::NoTime;

/// A timeout is the program's own choice, so the fault is its to change;
/// no timeout was made, so no database was reached with it.
impl Explain for NoTime {
    fn explain(&self, code: Code) -> Problem {
        Problem::new(
            code,
            "A timeout could not be made for the time given.",
            "No database was reached, so nothing was written.",
            "Give the timeout more than no time; an answer bound left unset waits as the statement and connect timeouts say.",
        )
        .with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        DATABASE = "ACME-1" { status: 500, title: "No database", docs: "Check the settings." }
    }

    #[test]
    fn no_time_says_what_a_timeout_is() {
        let problem = NoTime.explain(DATABASE);
        assert_eq!(problem.code(), DATABASE);
        assert_eq!(
            problem.what(),
            "A timeout could not be made for the time given."
        );
        assert_eq!(
            problem.means(),
            "No database was reached, so nothing was written."
        );
        assert_eq!(
            problem.todo(),
            "Give the timeout more than no time; an answer bound left unset waits as the statement and connect timeouts say."
        );
        assert_eq!(problem.detail(), Some("a timeout is more than no time"));
    }
}
