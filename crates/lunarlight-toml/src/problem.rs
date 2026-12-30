//! A file that was not read or not changed, explained.

use lunarlight_problem::file::{Held, said};
use lunarlight_problem::{Code, Explain, Problem};
use lunarlight_said::Sentence;

use crate::{Error, Kind, Reason, messages};

/// A file refused for this reason, explained without the place: what a
/// component that reads TOML through this crate hands its refusal to, and
/// what an [`Error`] is explained as, with the place it names as the
/// detail.
impl Explain for Kind {
    fn explain(&self, code: Code) -> Problem {
        let [what, means, todo] = sentences(*self);
        Problem::saying(code, &what, &means, &todo)
    }
}

/// A refusal explained as its kind is, with its own sentence, which names
/// the place, as the detail.
impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let [what, means, todo] = sentences(self.reason());
        Problem::saying(code, &what, &means, &todo).detailed(self)
    }
}

/// What a refusal of `kind` says: what happened, what it means and what to
/// do.
fn sentences(kind: Kind) -> [Sentence<'static>; 3] {
    match kind {
        Kind::TooLarge { .. } | Kind::TooManyLines { .. } | Kind::TooDeep { .. } => [
            messages::explained_what_larger(),
            said::larger(Held::ReadAndWritten),
            said::split(),
        ],
        Kind::NoPath => [
            messages::explained_what_no_path(),
            said::unchanged(),
            messages::explained_todo_no_path(),
        ],
        Kind::Mismatch => [
            messages::explained_what_mismatch(),
            said::unchanged(),
            messages::explained_todo_mismatch(),
        ],
        Kind::KeyExists => [
            messages::explained_what_key_exists(),
            said::unchanged(),
            messages::explained_todo_key_exists(),
        ],
        Kind::NoSource => [
            messages::explained_what_no_source(),
            said::unchanged(),
            messages::explained_todo_no_source(),
        ],
        Kind::SourceMismatch => [
            messages::explained_what_source_mismatch(),
            said::unchanged(),
            messages::explained_todo_source_mismatch(),
        ],
        Kind::Refused(reason) => refused(reason),
    }
}

/// What a refusal of a reader, or of the program's own check, says. What to do
/// is the [`fix`](Reason::fix) of the reason.
fn refused(reason: Reason) -> [Sentence<'static>; 3] {
    let (what, todo) = match reason {
        Reason::Refused => (
            messages::explained_what_refused(),
            messages::explained_todo_refused(),
        ),
        Reason::RefusedSetting => (
            messages::explained_what_refused_setting(),
            messages::explained_todo_refused_setting(),
        ),
        Reason::DuplicateKey => (
            messages::explained_what_duplicate_key(),
            messages::explained_todo_duplicate_key(),
        ),
        Reason::UnknownField => (
            messages::explained_what_unknown_field(),
            messages::explained_todo_unknown_field(),
        ),
        Reason::MissingField => (
            messages::explained_what_missing_field(),
            messages::explained_todo_missing_field(),
        ),
        Reason::DuplicateField => (
            messages::explained_what_duplicate_field(),
            messages::explained_todo_duplicate_field(),
        ),
        Reason::InvalidType => (
            messages::explained_what_invalid_type(),
            messages::explained_todo_invalid_type(),
        ),
        Reason::InvalidValue => (
            messages::explained_what_invalid_value(),
            messages::explained_todo_invalid_value(),
        ),
        Reason::InvalidLength => (
            messages::explained_what_invalid_length(),
            messages::explained_todo_invalid_length(),
        ),
        Reason::UnknownVariant => (
            messages::explained_what_unknown_variant(),
            messages::explained_todo_unknown_variant(),
        ),
    };
    // The file was read, and the program's own check refuses what one
    // setting says: none of them is taken while it does.
    let means = match reason {
        Reason::RefusedSetting => messages::explained_means_refused_setting(),
        _ => said::unread(),
    };
    [what, means, todo]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Limits, Toml, Value};

    const UNCHANGED: &str = "The file was left as it was.";
    const UNREAD: &str = "Nothing in the file was read.";
    const LARGER: &str = "The file is larger in one place than this application reads or writes.";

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
            Toml::read(&format!("a = {}", "[".repeat(81)), Limits::new()).unwrap_err(),
            read("").set(&["a"], &Value::Bool(true)).unwrap_err(),
            read("a = 1\n")
                .put(&["a", "b"], &Value::Bool(true))
                .unwrap_err(),
            read("a = 1\n")
                .insert(&[] as &[&str], "a", &Value::Bool(true))
                .unwrap_err(),
            read("").splice(&["t"], &read("[t]\n"), &["u"]).unwrap_err(),
            read("")
                .splice(&["t"], &read("x = 1\n"), &["x"])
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
                ("The file is larger than this application takes.", LARGER),
                ("The path names no setting the file has.", UNCHANGED),
                (
                    "The path goes through a setting of another kind than it names.",
                    UNCHANGED
                ),
                ("The file has that setting already.", UNCHANGED),
                (
                    "The path names no setting the file to take from has.",
                    UNCHANGED
                ),
                (
                    "The path goes through a setting of the file to take from of another kind than it names, or names no section of it.",
                    UNCHANGED
                ),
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
