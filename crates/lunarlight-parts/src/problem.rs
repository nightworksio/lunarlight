//! A list that is refused, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::{Error, Kind, messages};

/// What is wrong, and where, is in the detail.
impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let (what, todo) = match self.reason() {
            Kind::Empty => (messages::explained_tabs(), messages::explained_todo_empty()),
            Kind::Twice => (messages::explained_list(), messages::explained_todo_twice()),
            Kind::Many => (messages::explained_list(), messages::explained_todo_many()),
        };
        Problem::saying(code, &what, &messages::explained_means(), &todo).detailed(self)
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_said::Says as _;

    use super::*;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        LIST = "ACME-4" { status: 500, title: "No list", docs: "Give each row a key." }
    }

    #[test]
    fn each_refusal_says_what_to_do_about_it() {
        let cases = [
            (
                Error::new(Kind::Empty, None),
                "The tabs cannot be shown.",
                "Give the tabs at least one tab, or show the page without them.",
                "the list has nothing in it",
            ),
            (
                Error::new(Kind::Twice, Some(3)),
                "The list cannot be shown.",
                "Give each row or tab a key of its own.",
                "a key is in the list twice, at 3",
            ),
            (
                Error::new(Kind::Many, None),
                "The list cannot be shown.",
                "Show fewer rows at a time, such as those of one page or one filter.",
                "the list has more rows than are held",
            ),
        ];
        for (error, what, todo, detail) in cases {
            let problem = error.explain(LIST);
            assert_eq!(problem.code(), LIST);
            assert_eq!(problem.what(), what);
            assert_eq!(problem.means(), "What was shown before is as it was.");
            assert_eq!(problem.todo(), todo);
            assert_eq!(problem.detail(), Some(detail));
            assert!(problem.said().is_some(), "{error}");
            assert_eq!(
                problem.detail_said().map(lunarlight_said::Said::json),
                Some(error.said().json())
            );
        }
    }
}
