//! A spent budget, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::budget::Spent;

/// The same sentence as the error, with what to do about it. A spent budget
/// is a limit the caller set, so what to do is to look at the run before
/// raising it.
impl Explain for Spent {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self {
            Self::Requests(_) => {
                "Find out what asked for so many, and raise the budget if the run needs them."
            }
            Self::Bytes(_) => {
                "Find out what read so much, and raise the budget if the run needs it."
            }
        };
        Problem::new(
            code,
            format!("The request was not sent: {self}."),
            "Nothing was sent, so nothing was changed there, and no request of this run will be.",
            todo,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        SPENT = "ACME-2" { status: 429, title: "Budget spent", docs: "Raise the budget." }
    }

    #[test]
    fn a_spent_budget_says_which_and_what_to_do() {
        for (spent, what, todo) in [
            (
                Spent::Requests(200),
                "The request was not sent: the budget of 200 requests is spent.",
                "Find out what asked for so many, and raise the budget if the run needs them.",
            ),
            (
                Spent::Bytes(1),
                "The request was not sent: the budget of 1 byte is spent.",
                "Find out what read so much, and raise the budget if the run needs it.",
            ),
        ] {
            let problem = spent.explain(SPENT);
            assert_eq!(problem.code(), SPENT);
            assert_eq!(problem.what(), what);
            assert_eq!(
                problem.means(),
                "Nothing was sent, so nothing was changed there, and no request of this run will be."
            );
            assert_eq!(problem.todo(), todo);
        }
    }
}
