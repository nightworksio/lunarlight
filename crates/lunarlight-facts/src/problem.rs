//! A source that could not be read, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::Error;

/// Where it is wrong is in what happened, as a person finds it: the line and
/// the column. The parser's own sentence is the detail, with the word for it
/// that stays the same.
impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        Problem::new(
            code,
            format!(
                "The source could not be read at line {}, column {}.",
                self.at.position.line, self.at.position.column
            ),
            "What it holds from there on may be missing from what was read of it.",
            "Correct the source there, or leave the file out of what is read.",
        )
        .with_detail(&format!("{}: {}", self.code, self.message))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Lines;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        UNREAD = "ACME-1" { status: 422, title: "Unread source", docs: "Correct it." }
    }

    #[test]
    fn an_error_says_where_and_keeps_the_parser_s_words_as_detail() {
        let source = "first\nsecond {";
        let error = Error {
            code: "syntax",
            message: "nothing closes this brace".to_owned(),
            at: Lines::new(source).locate(13..14),
        };
        let problem = error.explain(UNREAD);
        assert_eq!(problem.code(), UNREAD);
        assert_eq!(
            problem.what(),
            "The source could not be read at line 2, column 8."
        );
        assert_eq!(
            problem.means(),
            "What it holds from there on may be missing from what was read of it."
        );
        assert_eq!(
            problem.todo(),
            "Correct the source there, or leave the file out of what is read."
        );
        assert_eq!(problem.detail(), Some("syntax: nothing closes this brace"));
    }
}
