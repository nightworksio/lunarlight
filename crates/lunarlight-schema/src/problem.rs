//! A schema that is not taken, a check that was not finished, or a model
//! that was not read, explained.

use lunarlight_problem::file::{Held, said};
use lunarlight_problem::{Code, Explain, Problem};

use crate::{Error, Kind, messages};

/// Each kind says what went wrong and what to do; the detail is the error
/// as it writes itself, with its document and place, and never a value of
/// the document checked.
impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        // It checks nothing, rather than some of what its author meant.
        let unchecked = messages::explained_unchecked();
        // The value is neither taken nor refused by the schema.
        let unfinished = messages::explained_unfinished();
        let (what, means, todo) = match self.reason() {
            Kind::Json(_) => {
                let what = if self.document().is_none() {
                    messages::explained_json_value()
                } else {
                    messages::explained_json_schema()
                };
                (what, said::unread(), said::repair())
            }
            Kind::Untaken => (
                messages::explained_untaken_what(),
                unchecked,
                messages::explained_untaken_todo(),
            ),
            Kind::Dialect => (
                messages::explained_dialect_what(),
                unchecked,
                messages::explained_dialect_todo(),
            ),
            Kind::Invalid | Kind::Pattern => (
                messages::explained_invalid_what(),
                unchecked,
                messages::explained_invalid_todo(),
            ),
            Kind::Remote => (
                messages::explained_remote_what(),
                unchecked,
                messages::explained_remote_todo(),
            ),
            Kind::Unresolved => (
                messages::explained_unresolved_what(),
                unchecked,
                messages::explained_unresolved_todo(),
            ),
            Kind::Duplicate => (
                messages::explained_duplicate_what(),
                unchecked,
                messages::explained_duplicate_todo(),
            ),
            Kind::Cycle => (
                messages::explained_cycle_what(),
                unchecked,
                messages::explained_cycle_todo(),
            ),
            // A schema past a limit is larger than is read; the value
            // checked is larger than is read where the JSON reader refused
            // it, and the check unfinished where the check stopped.
            Kind::TooLarge { .. } | Kind::TooDeep { .. } | Kind::TooMuch { .. } => {
                if self.document().is_some() {
                    (
                        messages::explained_too_large_what(),
                        said::larger(Held::Read),
                        said::split(),
                    )
                } else if self.offset().is_some() {
                    (
                        messages::explained_too_much_what(),
                        said::larger(Held::Read),
                        messages::explained_too_much_todo(),
                    )
                } else {
                    (
                        messages::explained_too_much_what(),
                        unfinished,
                        messages::explained_too_much_todo(),
                    )
                }
            }
            Kind::Unmodelled => (
                messages::explained_unmodelled_what(),
                messages::explained_untyped(),
                messages::explained_unmodelled_todo(),
            ),
        };
        Problem::saying(code, &what, &means, &todo).detailed(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Limits, Schema};

    const UNREAD: &str = "Nothing in the file was read.";
    const LARGER: &str = "The file is larger in one place than this application reads.";
    const UNTAKEN: &str = "Nothing was checked against the schema.";
    const UNFINISHED: &str = "The value was neither taken nor refused.";
    const UNMODELLED: &str = "No types were read from the schema.";

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        NO_SCHEMA = "ACME-1" { status: 422, title: "No schema", docs: "Send another schema." }
    }

    fn refused(text: &str) -> Error {
        Schema::read(text).unwrap_err()
    }

    #[test]
    fn each_kind_says_what_it_means_and_what_to_do() {
        let tight = Limits::new().nesting(1);
        let deep = Schema::read_all("", &[("", r#"{"items": {"items": {}}}"#)], &tight).unwrap();
        let cases = [
            (refused("{"), "The schema cannot be read.", UNREAD),
            (
                Schema::read("{}").unwrap().check("[").unwrap_err(),
                "The JSON cannot be read.",
                UNREAD,
            ),
            (
                refused(r#"{"minimun": 0}"#),
                "The schema uses a keyword that is not taken.",
                UNTAKEN,
            ),
            (
                refused(r#"{"$schema": "http://json-schema.org/draft-07/schema#"}"#),
                "The schema is of another dialect.",
                UNTAKEN,
            ),
            (
                refused(r#"{"minLength": -1}"#),
                "The schema holds a keyword it cannot.",
                UNTAKEN,
            ),
            (
                refused(r#"{"pattern": "(?=a)"}"#),
                "The schema holds a keyword it cannot.",
                UNTAKEN,
            ),
            (
                refused(r#"{"$ref": "https://example.com/a.json"}"#),
                "The schema refers to a document that was not given.",
                UNTAKEN,
            ),
            (
                refused(r##"{"$ref": "#/nothing"}"##),
                "The schema refers to a place that is not a schema.",
                UNTAKEN,
            ),
            (
                refused(r#"{"type": "string", "type": "number"}"#),
                "The schema gives one name twice.",
                UNTAKEN,
            ),
            (
                refused(r##"{"$ref": "#"}"##),
                "The schema reaches itself.",
                UNTAKEN,
            ),
            (
                Schema::read_all("", &[("", "{}")], &Limits::new().schemas(0)).unwrap_err(),
                "The schema is larger than this application takes.",
                LARGER,
            ),
            (
                deep.check("[[1]]").unwrap_err(),
                "The value is larger than this application checks.",
                UNFINISHED,
            ),
            (
                Schema::read_all("", &[("", "{}")], &Limits::new().bytes(2))
                    .unwrap()
                    .check("[1]")
                    .unwrap_err(),
                "The value is larger than this application checks.",
                LARGER,
            ),
            (
                Schema::read_all("", &[("", "{}")], &Limits::new().depth(0)).unwrap_err(),
                "The schema is larger than this application takes.",
                LARGER,
            ),
            (
                Schema::read(r#"{"not": {}}"#).unwrap().model().unwrap_err(),
                "The schema has no model of types.",
                UNMODELLED,
            ),
        ];
        for (error, what, means) in cases {
            let problem = error.explain(NO_SCHEMA);
            assert_eq!(problem.code(), NO_SCHEMA, "{error}");
            assert_eq!(problem.what(), what, "{error}");
            assert_eq!(problem.means(), means, "{error}");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
            // What to do is of the same group as what happened, where it is
            // the schema's own and not every file's.
            let said = problem.said().unwrap();
            if let Some(group) = said.what().id().strip_suffix(".what")
                && !(error.reason().is_bound() && error.document().is_some())
            {
                assert_eq!(said.todo().id(), format!("{group}.todo"));
            }
        }
    }
}
