//! A schema that is not taken, a check that was not finished, or a model
//! that was not read, explained.

use lunarlight_problem::file::{self, Held, REPAIR, SPLIT, UNREAD};
use lunarlight_problem::{Code, Explain, Problem};

use crate::{Error, Kind};

/// What it means that a document passes a limit.
const LARGER: &str = file::larger(Held::Read);

/// What it means that a schema is not taken: it checks nothing, rather
/// than some of what its author meant.
const UNTAKEN: &str = "Nothing was checked against the schema.";

/// What it means that a check was not finished: the value is neither taken
/// nor refused by the schema.
const UNFINISHED: &str = "The value was neither taken nor refused.";

/// What it means that a schema has no model of types: no types were read
/// from it, so nothing was generated or compared.
const UNMODELLED: &str = "No types were read from the schema.";

/// Each kind says what went wrong and what to do; the detail is the error
/// as it writes itself, with its document and place, and never a value of
/// the document checked.
impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = match self.reason() {
            Kind::Json if self.document().is_none() => ("The JSON cannot be read.", UNREAD, REPAIR),
            Kind::Json => ("The schema cannot be read.", UNREAD, REPAIR),
            Kind::Untaken => (
                "The schema uses a keyword that is not taken.",
                UNTAKEN,
                "Spell the keyword as JSON Schema 2020-12 does, or write the schema without it.",
            ),
            Kind::Dialect => (
                "The schema is of another dialect.",
                UNTAKEN,
                "Write the schema in JSON Schema 2020-12, and say so in `$schema` or leave it out.",
            ),
            Kind::Invalid | Kind::Pattern => (
                "The schema holds a keyword it cannot.",
                UNTAKEN,
                "Correct the keyword at that place.",
            ),
            Kind::Remote => (
                "The schema refers to a document that was not given.",
                UNTAKEN,
                "Hand over every document the schema refers to; nothing is fetched.",
            ),
            Kind::Unresolved => (
                "The schema refers to a place that is not a schema.",
                UNTAKEN,
                "Point the reference at a schema of its document.",
            ),
            Kind::Duplicate => (
                "The schema gives one name twice.",
                UNTAKEN,
                "Give each document, `$id`, `$anchor`, key and type a name of its own.",
            ),
            Kind::Cycle => (
                "The schema reaches itself.",
                UNTAKEN,
                "Read into the value before a schema refers back to itself.",
            ),
            Kind::TooLarge => (
                "The schema is larger than this application takes.",
                LARGER,
                SPLIT,
            ),
            Kind::TooDeep | Kind::TooMuch => (
                "The value is larger than this application checks.",
                UNFINISHED,
                "Check a smaller value, or raise the limits.",
            ),
            Kind::Unmodelled => (
                "The schema has no model of types.",
                UNMODELLED,
                "Write the type at that place as a struct, a union, a list, a map or a closed set.",
            ),
        };
        Problem::new(code, what, means, todo).with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Limits, Schema};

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
        }
    }
}
