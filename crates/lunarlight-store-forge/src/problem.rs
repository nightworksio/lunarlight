//! A branch that is not there, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::NoBranch;

/// What mends it is a branch, or a token that is shown it: nothing the
/// write held was wrong.
impl Explain for NoBranch {
    fn explain(&self, code: Code) -> Problem {
        Problem::new(
            code,
            "The store's branch is not there, or the token is not shown it.",
            "Nothing was written.",
            "Make the branch, or give the token access to it, then write again.",
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        BRANCH = "ACME-5" { status: 409, title: "No branch", docs: "Make the branch." }
    }

    #[test]
    fn a_branch_that_is_not_there_says_to_make_it() {
        let problem = NoBranch.explain(BRANCH);
        assert_eq!(problem.code(), BRANCH);
        assert_eq!(
            problem.what(),
            "The store's branch is not there, or the token is not shown it."
        );
        assert_eq!(problem.means(), "Nothing was written.");
        assert_eq!(
            problem.todo(),
            "Make the branch, or give the token access to it, then write again."
        );
    }
}
