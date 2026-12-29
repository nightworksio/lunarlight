//! A catalog that is not read, explained.

use lunarlight_problem::file::said;
use lunarlight_problem::{Code, Explain, Problem};

use crate::{Error, ErrorKind, messages};

/// What the reader of TOML says of a file that is none, and what is wrong
/// with one that is, with the file and the line as the detail: the key is
/// one the file's author wrote, and a problem goes to whoever called.
impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = match self.reason() {
            ErrorKind::Toml(kind) => return kind.explain(code).detailed(self),
            ErrorKind::NoFile => (
                messages::explained_no_file_what(),
                messages::explained_no_file_means(),
                messages::explained_no_file_todo(),
            ),
            ErrorKind::BadLanguage => (
                messages::explained_bad_language_what(),
                said::unread(),
                messages::explained_bad_language_todo(),
            ),
            ErrorKind::TooManyMessages { .. } => (
                messages::explained_too_many_what(),
                said::unread(),
                said::split(),
            ),
            _ => (
                messages::explained_unwritten_what(),
                said::unread(),
                said::repair(),
            ),
        };
        Problem::saying(code, &what, &means, &todo).detailed(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Catalog, Limits};

    const REPAIR: &str = "Check the file at that line, or ask for a copy that is whole.";
    const SPLIT: &str = "Check that it is the file you meant, and split it if it is.";

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        UNREAD_CATALOG = "ACME-1" { status: 422, title: "No catalog", docs: "Mend the file." }
    }

    /// What is said of the catalog of these files, and its detail.
    fn said(files: &[(&str, &str)], limits: Limits) -> [String; 4] {
        let problem = Catalog::read(files.iter().copied(), limits)
            .unwrap_err()
            .explain(UNREAD_CATALOG);
        assert!(problem.said().is_some() && problem.detail_said().is_some());
        [
            problem.what(),
            problem.means(),
            problem.todo(),
            problem.detail().unwrap(),
        ]
        .map(str::to_owned)
    }

    #[test]
    fn each_error_says_what_it_means_and_what_to_do() {
        const SETTINGS: (&str, &str) = ("catalog.toml", "prefix = \"acme\"\n");
        const ONE: (&str, &str) = ("en.toml", "[a]\nnote = \"n\"\nmessage = \"m\"\n");
        let limits = Limits::new();
        assert_eq!(
            said(&[SETTINGS], limits),
            [
                "A file of the message catalog is missing.",
                "No message was read.",
                "Write catalog.toml, which says what the catalog is of, and en.toml, which holds its messages in English.",
                "en.toml: the catalog has no such file",
            ]
        );
        assert_eq!(
            said(&[SETTINGS, ONE, ("nl_BE.toml", "")], limits),
            [
                "A file of the message catalog is named after no language.",
                "Nothing in the file was read.",
                "Name it by the language's tag, such as nl.toml or pt-BR.toml.",
                "nl_BE.toml: it is named after no language as its tag is written",
            ]
        );
        assert_eq!(
            said(&[SETTINGS, ONE], limits.messages(0)),
            [
                "A file of the message catalog holds more messages than are read.",
                "Nothing in the file was read.",
                SPLIT,
                "en.toml:1: it holds more than 0 messages",
            ]
        );
        assert_eq!(
            said(
                &[SETTINGS, ("en.toml", "[a]\nnote = \"n\"\nmessage = 1\n")],
                limits
            ),
            [
                "A file of the message catalog is not written as one is.",
                "Nothing in the file was read.",
                REPAIR,
                "en.toml:3: the value is of another type than its key takes",
            ]
        );
        let [what, means, _, detail] = said(&[("catalog.toml", "prefix = \n")], limits);
        assert_eq!(what, "The file is not TOML as this application reads it.");
        assert_eq!(means, "Nothing in the file was read.");
        assert_eq!(detail, "catalog.toml:1: it is not read as TOML (toml)");
    }
}
