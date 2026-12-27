//! A catalog that is not read, explained.

use lunarlight_problem::file::{REPAIR, SPLIT, UNREAD};
use lunarlight_problem::{Code, Explain, Problem};

use crate::{Error, ErrorKind};

/// What the reader of TOML says of a file that is none, and what is wrong
/// with one that is, with the file, the line and the key as the detail.
impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let what = match self.reason() {
            ErrorKind::Toml(kind) => {
                return kind.explain(code).with_detail(&self.to_string());
            }
            ErrorKind::NoFile => [
                "A file of the message catalog is missing.",
                "No message was read.",
                "Write catalog.toml, which says what the catalog is of, and en.toml, which holds its messages in English.",
            ],
            ErrorKind::BadLanguage => [
                "A file of the message catalog is named after no language.",
                UNREAD,
                "Name it by the language's tag, such as nl.toml or pt-BR.toml.",
            ],
            ErrorKind::TooManyMessages { .. } => [
                "A file of the message catalog holds more messages than are read.",
                UNREAD,
                SPLIT,
            ],
            _ => [
                "A file of the message catalog is not written as one is.",
                UNREAD,
                REPAIR,
            ],
        };
        Problem::of(code, what, self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Catalog, Limits};

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        UNREAD_CATALOG = "ACME-1" { status: 422, title: "No catalog", docs: "Mend the file." }
    }

    /// What is said of the catalog of these files, and its detail.
    fn said(files: &[(&str, &str)], limits: Limits) -> [String; 4] {
        let problem = Catalog::read(files.iter().copied(), limits)
            .unwrap_err()
            .explain(UNREAD_CATALOG);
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
                "en.toml:1: a: it holds more than 0 messages",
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
                "en.toml:3: a.message: the value is of another type than its key takes",
            ]
        );
        let [what, means, _, detail] = said(&[("catalog.toml", "prefix = \n")], limits);
        assert_eq!(what, "The file is not TOML as this application reads it.");
        assert_eq!(means, "Nothing in the file was read.");
        assert_eq!(
            detail,
            "catalog.toml:1: prefix: it is not read as TOML (toml)"
        );
    }
}
