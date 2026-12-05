//! A document that cannot be read, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::{Error, Kind};

/// What it means that a document is not XML.
const UNREAD: &str = "Nothing in the file was read.";

/// What it means that a document asks for what is never done.
const REFUSED: &str = "The file asks for something that is never done for a file from elsewhere, so nothing in it was read.";

/// What it means that a document passes a limit.
const LARGER: &str = "The file is larger in one place than this application reads.";

/// What to do about a document that is not XML.
const REPAIR: &str = "Check the file at that line, or ask for a copy that is whole.";

impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let (means, todo) = match self.kind() {
            Kind::Doctype => (
                REFUSED,
                "Remove the document type from the file, and write out what its entities stand for.",
            ),
            Kind::Entity => (
                REFUSED,
                "Write the character itself, or as a number such as &#160;, in place of the entity.",
            ),
            Kind::TooDeep { .. } | Kind::TooLong { .. } => (
                LARGER,
                "Check that it is the file you meant, and split it if it is.",
            ),
            Kind::Syntax
            | Kind::Character
            | Kind::DuplicateAttribute
            | Kind::Mismatched
            | Kind::Unclosed
            | Kind::NoRoot
            | Kind::SecondRoot
            | Kind::OutsideRoot => (UNREAD, REPAIR),
        };
        Problem::new(code, "The XML cannot be read.", means, todo).with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        NO_XML = "ACME-1" { status: 422, title: "No XML", docs: "Send another file." }
    }

    fn explained(text: &str) -> Problem {
        let error = crate::parse(text, crate::Options::new(2).text(1));
        error.expect_err("it is refused").explain(NO_XML)
    }

    #[test]
    fn each_kind_says_what_it_means_and_what_to_do() {
        let cases = [
            ("<!DOCTYPE a><a/>", REFUSED, "Remove the document type"),
            ("<a>&nbsp;</a>", REFUSED, "Write the character itself"),
            ("<a><b><c/></b></a>", LARGER, "Check that it is"),
            ("<a>ab</a>", LARGER, "Check that it is"),
            ("<a></b>", UNREAD, REPAIR),
        ];
        for (text, means, todo) in cases {
            let problem = explained(text);
            assert_eq!(problem.code(), NO_XML);
            assert_eq!(problem.what(), "The XML cannot be read.");
            assert_eq!(problem.means(), means, "{text}");
            assert!(problem.todo().starts_with(todo), "{text}");
        }
    }

    #[test]
    fn the_detail_is_the_line_and_the_kind() {
        let problem = explained("<a>\n&nbsp;</a>");
        assert_eq!(
            problem.detail(),
            Some("line 2: an entity is not one of the five XML defines")
        );
    }
}
