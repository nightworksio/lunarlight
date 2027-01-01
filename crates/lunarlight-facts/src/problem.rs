//! A source that could not be read, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::{Error, messages};

/// Where it is wrong is in what happened, as a person finds it: the line and
/// the column. The parser's own sentence is the detail, with the word for it
/// that stays the same.
impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let place = &self.at.position;
        Problem::saying(
            code,
            &messages::explained_what(place.line, place.column),
            &messages::explained_means(),
            &messages::explained_todo(),
        )
        .detailed(&messages::detail(self.kind.name(), self))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ErrorKind, Lines, Reason};

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        UNREAD = "ACME-1" { status: 422, title: "Unread source", docs: "Correct it." }
    }

    #[test]
    fn an_error_says_where_and_keeps_the_parser_s_words_as_detail() {
        let source = "first\nsecond {";
        let error = Error::new(
            ErrorKind::Syntax,
            Reason::parser("nothing closes this brace"),
            Lines::new(source).locate(13..14),
        );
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
        // A parser's words may quote the source, so they do not leave as JSON.
        assert_eq!(
            problem
                .detail_said()
                .map(lunarlight_said::Said::json)
                .as_deref(),
            Some(
                r#"{"id":"facts.detail","arguments":{"code":"syntax","what":{"id":"facts.parser","arguments":{"words":null}}}}"#
            )
        );
    }
}
