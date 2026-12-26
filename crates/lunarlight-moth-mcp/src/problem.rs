//! Why a tool is not listed, and why one that was called failed, explained.
//!
//! An error's own sentence is its problem's detail, which is kept for the
//! log and left out of the document a client is answered with, as every
//! problem's detail is.

use lunarlight_problem::{Code, Explain, Problem};

use crate::error::{McpError, McpErrorKind};
use crate::gives::ToolError;

/// An error by what is to be mended where the tool is listed.
impl Explain for McpError {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self.reason() {
            McpErrorKind::Name => {
                "Name it with ASCII letters, digits, `_`, `-` and `.`, 128 of them at most."
            }
            McpErrorKind::Schema => "Mend the schema the detail names.",
            McpErrorKind::Unlisted => "Name each tool once, or raise the server's limits.",
        };
        let said = [
            "A tool of the application is not listed.",
            "The application does not start.",
            todo,
        ];
        Problem::of(code, said, self)
    }
}

/// A tool's failure by whether its client was told why: the words it was told,
/// or the error it was not, are the detail.
impl Explain for ToolError {
    fn explain(&self, code: Code) -> Problem {
        let (todo, detail) = match (self.text(), self.error()) {
            (Some(text), _) => ("Call it again as the detail says.", text.to_owned()),
            (None, error) => (
                "Mend what the detail names; the caller was told only that it failed.",
                error.map(ToString::to_string).unwrap_or_default(),
            ),
        };
        let what = "A tool of the application failed.";
        Problem::new(code, what, "What it was called for was not done.", todo).with_detail(&detail)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        FAILED = "ACME-1" { status: 500, title: "Failed", docs: "See the detail." }
    }

    #[test]
    fn each_kind_says_what_to_mend_and_its_sentence_is_the_detail() {
        let todos: Vec<String> = McpErrorKind::ALL
            .into_iter()
            .map(|kind| {
                let error = McpError::of(kind, "t", std::fmt::Error);
                let problem = error.explain(FAILED);
                assert_eq!(problem.code(), FAILED);
                let detail = error.to_string();
                assert_eq!(problem.detail(), Some(detail.as_str()));
                problem.todo().to_owned()
            })
            .collect();
        assert_eq!(
            todos,
            [
                "Name it with ASCII letters, digits, `_`, `-` and `.`, 128 of them at most.",
                "Mend the schema the detail names.",
                "Name each tool once, or raise the server's limits.",
            ]
        );
    }

    #[test]
    fn a_tool_that_failed_says_whether_its_caller_was_told_why() {
        for (error, todo, detail) in [
            (
                ToolError::shown("Name a city."),
                "as the detail says",
                "Name a city.",
            ),
            (
                ToolError::hidden("the store is down"),
                "Mend",
                "the store is down",
            ),
        ] {
            let problem = error.explain(FAILED);
            assert!(problem.todo().contains(todo), "{problem:?}");
            assert_eq!(problem.detail(), Some(detail));
        }
    }
}
