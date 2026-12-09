//! A file that was not read or not changed, explained.

use lunarlight_problem::file::{self, Held, SPLIT, UNCHANGED};
use lunarlight_problem::{Code, Explain, Problem};

use crate::{Error, Kind};

/// What it means that a file passes a limit: as it is read, and as a
/// change would write it.
const LARGER: &str = file::larger(Held::ReadAndWritten);

impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = match self.reason() {
            // The YAML reader words its own refusals, an edit's among them.
            Kind::Yaml(kind) => return kind.explain(code).with_detail(&self.to_string()),
            Kind::TooLarge { .. } | Kind::TooManyLines { .. } => (
                "The file is larger than this application takes.",
                LARGER,
                SPLIT,
            ),
            Kind::LineBreak => (
                "A value holds a line end, which the file holds no value across.",
                UNCHANGED,
                "Write the value on one line.",
            ),
            Kind::Key => (
                "The setting's name cannot be written in this file.",
                UNCHANGED,
                "Name the setting as the file's own settings are named.",
            ),
            Kind::Path => (
                "The path names no place this kind of file has.",
                UNCHANGED,
                "Check the path against the kind of file it is asked of.",
            ),
            Kind::Marks => (
                "The marks of the region or the file could be taken for each other.",
                UNCHANGED,
                "Give each mark text of its own, on one line.",
            ),
            Kind::Body => (
                "What would go into the region holds a line that starts as one of its marks.",
                UNCHANGED,
                "Take that line out of what is written into the region.",
            ),
            Kind::Nested => (
                "A list within a list has no place in the file.",
                UNCHANGED,
                "Write the list's items as a list of text, or each under a key of its own.",
            ),
            Kind::Unclosed => (
                "A setting in the file opens a quote that nothing closes.",
                UNCHANGED,
                "Close the quote, or take the setting out, and set the value again.",
            ),
        };
        Problem::new(code, what, means, todo).with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ini::Value;
    use crate::{Dotenv, Format, Ini, Limits, Regions, path};
    use lunarlight_problem::file::UNREAD;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        NOT_SET = "ACME-1" { status: 422, title: "Not set", docs: "Set it by hand." }
    }

    #[test]
    fn every_refusal_says_what_happened_and_what_to_do() {
        let mut file = Dotenv::read("A=1\n", Limits::new().bytes(5)).unwrap();
        let errors = [
            Dotenv::read("abc", Limits::new().bytes(2)).unwrap_err(),
            Dotenv::read("a\nb\n", Limits::new().lines(1)).unwrap_err(),
            file.set("A", "1234").unwrap_err(),
            file.set("A B", "1").unwrap_err(),
            path::get(Format::Dotenv, "", &["a", "b"], &Limits::new()).unwrap_err(),
            Regions::new("#", "#").unwrap_err(),
            Regions::new("# >", "# <")
                .unwrap()
                .put("", "x", "# < x")
                .unwrap_err(),
            path::get(Format::Yaml, "[", &["a"], &Limits::new()).unwrap_err(),
            path::set(Format::Yaml, "a: {}\n", &["a", "b"], "1", &Limits::new()).unwrap_err(),
            Regions::new("# >", "# <")
                .unwrap()
                .put("", "a\nb", "")
                .unwrap_err(),
            path::set(Format::Dotenv, "A=\"open\n", &["B"], "a b", &Limits::new()).unwrap_err(),
            Ini::read("", Limits::new())
                .unwrap()
                .set_value(None, "k", &Value::List(vec![Value::List(vec![])]))
                .unwrap_err(),
        ];
        let said: Vec<(String, String)> = errors
            .iter()
            .map(|error| {
                let problem = error.explain(NOT_SET);
                assert_eq!(problem.code(), NOT_SET);
                assert_eq!(problem.detail(), Some(error.to_string().as_str()));
                (problem.what().to_owned(), problem.means().to_owned())
            })
            .collect();
        let said: Vec<(&str, &str)> = said
            .iter()
            .map(|(what, means)| (what.as_str(), means.as_str()))
            .collect();
        assert_eq!(
            said,
            [
                ("The file is larger than this application takes.", LARGER),
                ("The file is larger than this application takes.", LARGER),
                ("The file is larger than this application takes.", LARGER),
                (
                    "The setting's name cannot be written in this file.",
                    UNCHANGED
                ),
                ("The path names no place this kind of file has.", UNCHANGED),
                (
                    "The marks of the region or the file could be taken for each other.",
                    UNCHANGED
                ),
                (
                    "What would go into the region holds a line that starts as one of its marks.",
                    UNCHANGED
                ),
                ("The YAML cannot be read.", UNREAD),
                ("The setting would be added inside braces.", UNCHANGED),
                (
                    "A value holds a line end, which the file holds no value across.",
                    UNCHANGED
                ),
                (
                    "A setting in the file opens a quote that nothing closes.",
                    UNCHANGED
                ),
                ("A list within a list has no place in the file.", UNCHANGED),
            ]
        );
    }
}
