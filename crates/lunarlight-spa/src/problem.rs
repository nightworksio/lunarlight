//! An app that is not served, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::Error;

/// What is wrong is the detail, with the file, the path or the element it is
/// wrong with: each is the application's own.
impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        Problem::new(
            code,
            "The built app cannot be served as it was handed over.",
            "Nothing of it is served: a page that lacks a file, or that its own policy stops, is a blank page to whoever opens it.",
            "Put right what the detail names, build the app again, and start the application.",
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
        UNSERVED = "ACME-3" { status: 500, title: "No app", docs: "Build it again." }
    }

    #[test]
    fn what_is_wrong_is_the_detail() {
        let error = Error::new(Kind::Missing, "/app.js");
        let problem = error.explain(UNSERVED);
        assert_eq!(problem.code(), UNSERVED);
        assert!(problem.what().starts_with("The built app"));
        assert!(problem.means().starts_with("Nothing of it is served"));
        assert!(problem.todo().starts_with("Put right"));
        assert_eq!(problem.detail(), Some(error.to_string().as_str()));
    }
}
