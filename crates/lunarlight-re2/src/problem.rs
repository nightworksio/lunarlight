//! An expression that is not RE2's, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::{Error, messages};

/// The words are Go's, which are what a person looks up, and quote the
/// part of the expression they are about: the one who wrote it reads them.
impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        Problem::saying(
            code,
            &messages::explained_unread(),
            &messages::explained_unmatched(),
            &messages::explained_mend(),
        )
        .detailed(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        NO_RE2 = "ACME-1" { status: 422, title: "No expression", docs: "Mend the expression." }
    }

    #[test]
    fn a_refusal_says_what_go_says() {
        let problem = crate::rust("a**").unwrap_err().explain(NO_RE2);
        assert_eq!(problem.code(), NO_RE2);
        assert_eq!(
            [problem.what(), problem.means(), problem.todo()],
            [
                "The regular expression cannot be read.",
                "It is not in the syntax of RE2, so nothing was matched by it.",
                "Mend the part of the expression the detail names.",
            ]
        );
        assert_eq!(
            problem.detail(),
            Some("invalid nested repetition operator: `**`")
        );
        // What is quoted is the expression's, which no reader of the JSON is owed.
        assert_eq!(
            problem
                .detail_said()
                .map(lunarlight_said::Said::json)
                .as_deref(),
            Some(r#"{"id":"re2.nested","arguments":{"written":null}}"#)
        );
    }
}
