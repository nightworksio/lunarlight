//! A file that was not read or not changed, explained.

use lunarlight_problem::file::{self, Held, SPLIT, UNCHANGED, UNREAD};
use lunarlight_problem::{Code, Explain, Problem};

use crate::{Error, Kind};

/// What it means that a file passes a limit: as it is read, and as a
/// change would write it.
const LARGER: &str = file::larger(Held::ReadAndWritten);

impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = match self.reason() {
            // The YAML reader words its own refusals, an edit's among them,
            // and so do the TOML reader and the JSON reader.
            Kind::Yaml(kind) => return kind.explain(code).with_detail(&self.to_string()),
            Kind::Toml(kind) => return kind.explain(code).with_detail(&self.to_string()),
            Kind::Json(kind) => return kind.explain(code).with_detail(&self.to_string()),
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
            Kind::NoPath => (
                "The path names no setting the file has.",
                UNCHANGED,
                "Check the path against the file, or add the setting where it is missing.",
            ),
            Kind::Mismatch => (
                "The path goes through a setting of another kind than it names.",
                UNCHANGED,
                "Check each step of the path against what the file holds there.",
            ),
            Kind::NotScalar => (
                "The path names a part of the file that holds more than one value.",
                UNCHANGED,
                "Name one of the values it holds, or take the part out by hand.",
            ),
            Kind::KeyExists => (
                "The file has that setting already.",
                UNCHANGED,
                "Set the setting that is there, or add one of another name.",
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
            Kind::Php(reason) => php(reason),
            Kind::Xml(reason) => xml(reason),
            Kind::Unclosed => (
                "A setting in the file opens a quote that nothing closes.",
                UNCHANGED,
                "Close the quote, or take the setting out, and set the value again.",
            ),
        };
        Problem::new(code, what, means, todo).with_detail(&self.to_string())
    }
}

/// What a refusal of a PHP file means: one that is not read is left as
/// it is, and so is one an expression was to be written into.
const fn php(reason: crate::php::Reason) -> (&'static str, &'static str, &'static str) {
    use crate::php::Reason as Php;
    match reason {
        Php::Expression => (
            "The value holds code, which is never written into the file.",
            UNCHANGED,
            "Write the code into the file by hand, or set a text or an array.",
        ),
        Php::NoArray => (
            "The file returns no array that is written in it.",
            UNREAD,
            "Write the settings as an array the file returns.",
        ),
        Php::TooDeep => (
            "The file's arrays are nested deeper than this application reads.",
            UNREAD,
            "Move the deepest settings into an array of their own.",
        ),
        Php::Refused => (
            "The file is not PHP as this application reads it.",
            UNREAD,
            "Correct the file at that place, as PHP writes it.",
        ),
    }
}

/// What a refusal of an XML file means, or of a value to write into one.
const fn xml(reason: crate::xml::Reason) -> (&'static str, &'static str, &'static str) {
    use crate::xml::Reason as Xml;
    match reason {
        Xml::Doctype => (
            "The file has a document type, which this application never reads.",
            UNREAD,
            "Take the document type out, and write out what its entities stand for.",
        ),
        Xml::Entity => (
            "The file names a character by a name XML does not define.",
            UNREAD,
            "Write the character itself, or as a number such as &#160;.",
        ),
        Xml::TooDeep => (
            "The file's elements are nested deeper than this application reads.",
            UNREAD,
            "Move the deepest settings nearer to the top of the file.",
        ),
        Xml::NoRoot | Xml::Malformed => (
            "The file is not XML.",
            UNREAD,
            "Correct the file at that place, as XML is written.",
        ),
        Xml::Unwritable => (
            "The value holds a control character, which XML has no way to write.",
            UNCHANGED,
            "Take the character out of the value.",
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ini::Value;
    use crate::{Dotenv, Format, Ini, Limits, Regions, Toml, path, toml};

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
                .put(None, "k", &Value::List(vec![Value::List(vec![])]))
                .unwrap_err(),
            Error::from(
                Toml::read("", Limits::new())
                    .unwrap()
                    .set(&["a"], &toml::Value::Bool(true))
                    .unwrap_err(),
            ),
            Error::from(
                Toml::read("a = 1\n", Limits::new())
                    .unwrap()
                    .put(&["a", "b"], &toml::Value::Bool(true))
                    .unwrap_err(),
            ),
            Error::from(
                Toml::read("a = 1\n", Limits::new())
                    .unwrap()
                    .insert(&[] as &[&str], "a", &toml::Value::Bool(true))
                    .unwrap_err(),
            ),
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
                ("The path names no setting the file has.", UNCHANGED),
                (
                    "The path goes through a setting of another kind than it names.",
                    UNCHANGED
                ),
                ("The file has that setting already.", UNCHANGED),
            ]
        );
    }

    #[test]
    fn a_json_and_an_xml_file_refused_say_why_and_what_to_do() {
        let reads =
            |format, text: &str| path::get(format, text, &["a"], &Limits::new()).unwrap_err();
        let writes = |format, text: &str, value: &str| {
            path::set(format, text, &["a"], value, &Limits::new()).unwrap_err()
        };
        let deep = "<a>".repeat(crate::xml::MOST_DEPTH + 1);
        let errors = [
            reads(Format::Json, "{"),
            writes(Format::Json, "{\"a\": []}", "1"),
            reads(Format::Xml, "<!DOCTYPE a><a/>"),
            reads(Format::Xml, "<a>&b;</a>"),
            reads(Format::Xml, &deep),
            reads(Format::Xml, ""),
            reads(Format::Xml, "<a>"),
            writes(Format::Xml, "<a/>", "\u{1}"),
        ];
        let said = errors.map(|error| {
            let problem = error.explain(NOT_SET);
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
            (problem.what().to_owned(), problem.means().to_owned())
        });
        let expected = [
            ("The JSON cannot be read.", UNREAD),
            (
                "The path names a part of the file that holds more than one value.",
                UNCHANGED,
            ),
            (
                "The file has a document type, which this application never reads.",
                UNREAD,
            ),
            (
                "The file names a character by a name XML does not define.",
                UNREAD,
            ),
            (
                "The file's elements are nested deeper than this application reads.",
                UNREAD,
            ),
            ("The file is not XML.", UNREAD),
            ("The file is not XML.", UNREAD),
            (
                "The value holds a control character, which XML has no way to write.",
                UNCHANGED,
            ),
        ];
        assert_eq!(
            said,
            expected.map(|(what, means)| (what.to_owned(), means.to_owned()))
        );
    }

    #[test]
    fn a_path_a_file_has_no_setting_for_is_refused_as_that_file_s_own() {
        let mut dotenv = Dotenv::read("A=1\n", Limits::new()).unwrap();
        let mut php = crate::Php::read("<?php return ['a' => 1];", Limits::new()).unwrap();
        let errors = [
            dotenv.set("B", "1").unwrap_err(),
            php.set(&["a", "b"], &crate::php::Value::Text("1".to_owned()))
                .unwrap_err(),
            dotenv.insert("A", "2").unwrap_err(),
        ];
        let said = errors.map(|error| {
            let problem = error.explain(NOT_SET);
            assert_eq!(problem.means(), UNCHANGED);
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
            [problem.what(), problem.todo()].map(str::to_owned)
        });
        assert_eq!(
            said,
            [
                [
                    "The path names no setting the file has.",
                    "Check the path against the file, or add the setting where it is missing.",
                ],
                [
                    "The path goes through a setting of another kind than it names.",
                    "Check each step of the path against what the file holds there.",
                ],
                [
                    "The file has that setting already.",
                    "Set the setting that is there, or add one of another name.",
                ],
            ]
            .map(|row| row.map(str::to_owned))
        );
    }

    #[test]
    fn every_refusal_of_a_toml_reader_says_the_file_was_not_read_and_what_to_fix() {
        let said = [
            ("duplicate key", "A key is written twice in one table."),
            (
                "unknown field `a`",
                "The file names a setting this application does not read.",
            ),
            (
                "missing field `a`",
                "A setting this application needs is missing.",
            ),
            ("duplicate field `a`", "A setting is given twice."),
            (
                "invalid type: integer `1`, expected a string",
                "A setting's value is not of the type this application reads.",
            ),
            (
                "invalid value: integer `300`, expected u8",
                "A setting's value is not one this application takes.",
            ),
            (
                "invalid length 1, expected 2",
                "A setting holds more or fewer items than this application takes.",
            ),
            (
                "unknown variant `a`, expected `b`",
                "A setting's value is not one of the names this application takes.",
            ),
            (
                "invalid basic string",
                "The file is not TOML as this application reads it.",
            ),
        ];
        let mut todos = std::collections::BTreeSet::new();
        for (message, what) in said {
            let error = Error::toml("a = 1\n", Some(4..5), message);
            let problem = error.explain(NOT_SET);
            assert_eq!(problem.what(), what, "{message}");
            assert_eq!(problem.means(), UNREAD);
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
            // What to do is the fix the error carries.
            assert_eq!(Some(problem.todo()), error.fix(), "{message}");
            todos.insert(problem.todo().to_owned());
        }
        // Each says what to do of its own.
        assert_eq!(todos.len(), 9);
    }

    #[test]
    fn a_setting_the_program_refuses_says_it_was_read_and_what_to_fix() {
        let error = Error::toml_setting("[server]\nport = 1\n", &["server", "port"]);
        let problem = error.explain(NOT_SET);
        assert_eq!(
            (problem.what(), problem.means(), problem.todo()),
            (
                "This application refuses a setting in the file by a check of its own.",
                "The application takes none of the file's settings while one is refused.",
                "Change the setting at that place to one this application takes.",
            )
        );
        assert_eq!(
            problem.detail(),
            Some("line 2, column 1: the program refuses the setting")
        );
        assert_eq!(error.fix(), Some(problem.todo()));
    }

    #[test]
    fn a_php_file_refused_says_whether_it_was_read_and_what_to_do() {
        let refused = |text: &str| crate::Php::read(text, Limits::new()).unwrap_err();
        let mut file = crate::Php::read("<?php return [];", Limits::new()).unwrap();
        let errors = [
            refused("<?php return [;"),
            refused(&format!("<?php return {};", "[".repeat(81))),
            refused("<?php return 1;"),
            file.put(&["a"], &crate::php::Value::Expression)
                .unwrap_err(),
        ];
        let said: Vec<[String; 3]> = errors
            .iter()
            .map(|error| {
                let problem = error.explain(NOT_SET);
                [problem.what(), problem.means(), problem.todo()].map(str::to_owned)
            })
            .collect();
        assert_eq!(
            said,
            [
                [
                    "The file is not PHP as this application reads it.",
                    UNREAD,
                    "Correct the file at that place, as PHP writes it.",
                ],
                [
                    "The file's arrays are nested deeper than this application reads.",
                    UNREAD,
                    "Move the deepest settings into an array of their own.",
                ],
                [
                    "The file returns no array that is written in it.",
                    UNREAD,
                    "Write the settings as an array the file returns.",
                ],
                [
                    "The value holds code, which is never written into the file.",
                    UNCHANGED,
                    "Write the code into the file by hand, or set a text or an array.",
                ],
            ]
            .map(|row| row.map(str::to_owned))
        );
    }
}
