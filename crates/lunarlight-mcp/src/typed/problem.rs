//! Why a tool is not listed, and why one that was called failed, explained.
//!
//! An error's own sentence is its problem's detail, which is kept for the
//! log and left out of the document a client is answered with, as every
//! problem's detail is.

use lunarlight_problem::{Code, Explain, Problem};

use crate::messages;

use super::error::{McpError, McpErrorKind};
use super::gives::ToolError;

/// An error by what is to be mended where the tool is listed.
impl Explain for McpError {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self.reason() {
            McpErrorKind::Name => messages::explained_typed_unlisted_name(),
            McpErrorKind::Schema => messages::explained_typed_unlisted_schema(),
            McpErrorKind::Unlisted => messages::explained_typed_unlisted_once(),
        };
        Problem::saying(
            code,
            &messages::explained_typed_unlisted_what(),
            &messages::explained_typed_unlisted_means(),
            &todo,
        )
        .detailed(self)
    }
}

/// A tool's failure by whether its client was told why: the words it was told,
/// or the error it was not, are the detail.
impl Explain for ToolError {
    fn explain(&self, code: Code) -> Problem {
        let (todo, detail) = match (self.text(), self.error()) {
            (Some(text), _) => (messages::explained_typed_failed_shown(), text.to_owned()),
            (None, error) => (
                messages::explained_typed_failed_hidden(),
                error.map(ToString::to_string).unwrap_or_default(),
            ),
        };
        Problem::saying(
            code,
            &messages::explained_typed_failed_what(),
            &messages::explained_typed_failed_means(),
            &todo,
        )
        .with_detail(&detail)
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
                let error = McpError::of(kind, "t", crate::Error::new(crate::Reason::Name));
                let problem = error.explain(FAILED);
                assert_eq!(problem.code(), FAILED);
                let detail = error.to_string();
                assert_eq!(problem.detail(), Some(detail.as_str()));
                assert!(problem.said().is_some() && problem.detail_said().is_some());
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
            assert!(problem.said().is_some() && problem.detail_said().is_none());
        }
    }
}
