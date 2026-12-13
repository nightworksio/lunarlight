//! A file that was not read or not changed, explained.

use lunarlight_problem::file::{self, Held, SPLIT, UNCHANGED, UNREAD};
use lunarlight_problem::{Code, Explain, Problem};

use crate::{Error, Kind, Toml};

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
            Kind::Toml(reason) => toml(reason),
            Kind::Unclosed => (
                "A setting in the file opens a quote that nothing closes.",
                UNCHANGED,
                "Close the quote, or take the setting out, and set the value again.",
            ),
        };
        Problem::new(code, what, means, todo).with_detail(&self.to_string())
    }
}

/// What a TOML reader's refusal means: the program read none of its
/// settings, and the file's author fixes the one at the error's place.
const fn toml(reason: Toml) -> (&'static str, &'static str, &'static str) {
    match reason {
        Toml::DuplicateKey => (
            "A key is written twice in one table.",
            UNREAD,
            "Keep one of the two, or move one into the table it belongs in.",
        ),
        Toml::UnknownField => (
            "The file names a setting this application does not read.",
            UNREAD,
            "Take the setting out, or correct its name.",
        ),
        Toml::MissingField => (
            "A setting this application needs is missing.",
            UNREAD,
            "Add the setting to the table it belongs in.",
        ),
        Toml::DuplicateField => ("A setting is given twice.", UNREAD, "Keep one of the two."),
        Toml::InvalidType => (
            "A setting's value is not of the type this application reads.",
            UNREAD,
            "Write the value as the type the setting takes, such as text in quotes.",
        ),
        Toml::InvalidValue => (
            "A setting's value is not one this application takes.",
            UNREAD,
            "Write a value the setting takes.",
        ),
        Toml::InvalidLength => (
            "A setting holds more or fewer items than this application takes.",
            UNREAD,
            "Give the setting as many items as it takes.",
        ),
        Toml::UnknownVariant => (
            "A setting's value is not one of the names this application takes.",
            UNREAD,
            "Write one of the names the setting takes.",
        ),
        Toml::Refused => (
            "The file is not TOML as this application reads it.",
            UNREAD,
            "Correct the file at that place, as TOML writes it.",
        ),
        // The file was read, and the program's own check refuses what one
        // setting says: none of them is taken while it does.
        Toml::RefusedSetting => (
            "This application refuses a setting in the file by a check of its own.",
            "The application takes none of the file's settings while one is refused.",
            "Change the setting at that place to one this application takes.",
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ini::Value;
    use crate::{Dotenv, Format, Ini, Limits, Regions, path};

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
    }
}
