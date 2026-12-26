//! A shortcut that is refused, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::Error;

/// Which shortcut it is and what is wrong with it are in the detail, since
/// each is put right where it is listed.
impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        Problem::new(
            code,
            "A keyboard shortcut cannot be used.",
            "The shortcuts are as they were before it was asked for.",
            "Give it other keys, or say in its place in the list what it takes over.",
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
        SHORTCUT = "ACME-3" { status: 422, title: "No shortcut", docs: "Choose other keys." }
    }

    #[test]
    fn the_detail_says_which_shortcut_and_why() {
        let error = Error::of(Kind::Clash, 1, Some(0));
        let problem = error.explain(SHORTCUT);
        assert_eq!(problem.code(), SHORTCUT);
        assert_eq!(problem.what(), "A keyboard shortcut cannot be used.");
        assert!(
            problem
                .means()
                .starts_with("The shortcuts are as they were")
        );
        assert!(problem.todo().starts_with("Give it other keys"));
        assert_eq!(problem.detail(), Some(error.to_string().as_str()));
    }
}
