//! A list that is refused, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::Error;

/// What is wrong, and where, is in the detail.
impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        Problem::new(
            code,
            "The list cannot be shown.",
            "What was shown before is as it was.",
            "Give each row a key of its own, and show fewer rows where there are too many.",
        )
        .with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Kind;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        LIST = "ACME-4" { status: 500, title: "No list", docs: "Give each row a key." }
    }

    #[test]
    fn the_detail_says_what_is_wrong_and_where() {
        let error = Error::new(Kind::Twice, Some(3));
        let problem = error.explain(LIST);
        assert_eq!(problem.code(), LIST);
        assert_eq!(problem.what(), "The list cannot be shown.");
        assert!(problem.means().starts_with("What was shown before"));
        assert!(problem.todo().starts_with("Give each row a key"));
        assert_eq!(problem.detail(), Some("a key is in the list twice, at 3"));
    }
}
