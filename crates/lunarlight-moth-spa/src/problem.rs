//! An app an application does not serve, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::SpaError;

/// The path is in the detail: it is the application's own.
impl Explain for SpaError {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self {
            Self::Route(_) => {
                "Give the route or the app's path another address; the routes of an API are best under one prefix of their own."
            }
            Self::Prefixed { .. } => {
                "Add the app outside the group, or build it for the prefix and name its paths whole."
            }
        };
        Problem::new(
            code,
            "The application cannot serve its app.",
            "It does not start, as an address of it would answer with another thing than it means to.",
            todo,
        )
        .with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_moth::RouteError;

    use super::*;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        UNSERVED = "ACME-4" { status: 500, title: "No app", docs: "Move the route." }
    }

    #[test]
    fn each_error_says_what_to_do_about_it() {
        let route = SpaError::Route(RouteError::FallbackRepeated);
        let prefixed = SpaError::Prefixed {
            path: "/".to_owned(),
        };
        for (error, todo) in [(route, "another address"), (prefixed, "outside the group")] {
            let problem = error.explain(UNSERVED);
            assert_eq!(problem.code(), UNSERVED);
            assert!(problem.todo().contains(todo), "{problem:?}");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
    }
}
