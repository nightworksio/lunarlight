//! A file that was not read or not changed, explained.

use lunarlight_problem::file::{self, Held, SPLIT, UNCHANGED, UNREAD};
use lunarlight_problem::{Code, Explain, Problem};

use crate::{Error, Kind, Reason};

/// What it means that a file passes a limit: as it is read, and as a
/// change would write it.
const LARGER: &str = file::larger(Held::ReadAndWritten);

/// A file refused for this reason, explained without the place: what a
/// component that reads TOML through this crate hands its refusal to, and
/// what an [`Error`] is explained as, with the place it names as the
/// detail.
impl Explain for Kind {
    fn explain(&self, code: Code) -> Problem {
        let [what, means, todo] = said(*self);
        Problem::new(code, what, means, todo)
    }
}

/// A refusal explained as its kind is, with its own sentence, which names
/// the place, as the detail.
impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        Problem::of(code, said(self.reason()), self)
    }
}

/// What happened, what it means and what to do, for a file refused as
/// `kind`.
const fn said(kind: Kind) -> [&'static str; 3] {
    match kind {
        Kind::TooLarge { .. } | Kind::TooManyLines { .. } => [
            "The file is larger than this application takes.",
            LARGER,
            SPLIT,
        ],
        Kind::NoPath => [
            "The path names no setting the file has.",
            UNCHANGED,
            "Check the path against the file, or add the setting where it is missing.",
        ],
        Kind::Mismatch => [
            "The path goes through a setting of another kind than it names.",
            UNCHANGED,
            "Check each step of the path against what the file holds there.",
        ],
        Kind::KeyExists => [
            "The file has that setting already.",
            UNCHANGED,
            "Set the setting that is there, or add one of another name.",
        ],
        Kind::Refused(reason) => refused(reason),
    }
}

/// What a TOML reader's refusal means: the program read none of its
/// settings, and the file's author fixes the one at the error's place, as
/// the reason's own [`fix`](Reason::fix) says.
const fn refused(reason: Reason) -> [&'static str; 3] {
    let what = match reason {
        Reason::DuplicateKey => "A key is written twice in one table.",
        Reason::UnknownField => "The file names a setting this application does not read.",
        Reason::MissingField => "A setting this application needs is missing.",
        Reason::DuplicateField => "A setting is given twice.",
        Reason::InvalidType => "A setting's value is not of the type this application reads.",
        Reason::InvalidValue => "A setting's value is not one this application takes.",
        Reason::InvalidLength => "A setting holds more or fewer items than this application takes.",
        Reason::UnknownVariant => {
            "A setting's value is not one of the names this application takes."
        }
        Reason::Refused => "The file is not TOML as this application reads it.",
        Reason::RefusedSetting => {
            "This application refuses a setting in the file by a check of its own."
        }
    };
    // The file was read, and the program's own check refuses what one
    // setting says: none of them is taken while it does.
    let means = match reason {
        Reason::RefusedSetting => {
            "The application takes none of the file's settings while one is refused."
        }
        _ => UNREAD,
    };
    [what, means, reason.fix()]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Limits, Toml, Value};

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        NOT_SET = "ACME-1" { status: 422, title: "Not set", docs: "Set it by hand." }
    }

    #[test]
    fn every_refusal_of_a_file_says_what_happened_and_what_to_do() {
        let read = |text: &str| Toml::read(text, Limits::new()).unwrap();
        let errors = [
            Toml::read("abc", Limits::new().bytes(2)).unwrap_err(),
            Toml::read("a = 1\nb = 2\n", Limits::new().lines(1)).unwrap_err(),
            read("").set(&["a"], &Value::Bool(true)).unwrap_err(),
            read("a = 1\n")
                .put(&["a", "b"], &Value::Bool(true))
                .unwrap_err(),
            read("a = 1\n")
                .insert(&[] as &[&str], "a", &Value::Bool(true))
                .unwrap_err(),
        ];
        let said: Vec<(String, String)> = errors
            .iter()
            .map(|error| {
                let problem = error.explain(NOT_SET);
                assert_eq!(problem.code(), NOT_SET);
                assert_eq!(problem.detail(), Some(error.to_string().as_str()));
                // The kind alone says the same, without the place.
                let unplaced = error.reason().explain(NOT_SET);
                assert_eq!(unplaced.what(), problem.what());
                assert_eq!(unplaced.detail(), None);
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
            let error = Error::refused("a = 1\n", Some(4..5), message);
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
        let error = Error::setting("[server]\nport = 1\n", &["server", "port"]);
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
}
