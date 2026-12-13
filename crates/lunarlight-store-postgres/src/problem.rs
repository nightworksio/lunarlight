//! The refusals of this adapter's own, explained. A store's errors are
//! explained by `lunarlight-store`'s `problem` feature.

use lunarlight_problem::{Code, Explain, Problem};

use crate::bound::NoAnswer;

/// An answer bound is the program's own choice, so the fault is its to
/// change; no bound was made, so no database was reached with it.
impl Explain for NoAnswer {
    fn explain(&self, code: Code) -> Problem {
        Problem::new(
            code,
            "An answer bound could not be made for the time given.",
            "No database was reached, so nothing was written.",
            "Give the answer bound more than no time, or leave it unset to wait as the timeouts say.",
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
    fn no_answer_says_what_a_bound_is() {
        let problem = NoAnswer.explain(DATABASE);
        assert_eq!(problem.code(), DATABASE);
        assert_eq!(
            problem.what(),
            "An answer bound could not be made for the time given."
        );
        assert_eq!(
            problem.means(),
            "No database was reached, so nothing was written."
        );
        assert_eq!(
            problem.todo(),
            "Give the answer bound more than no time, or leave it unset to wait as the timeouts say."
        );
        assert_eq!(
            problem.detail(),
            Some("an answer is waited for more than no time")
        );
    }
}
