//! A document that cannot be read, explained.

use lunarlight_problem::file::{self, Held, REPAIR, SPLIT, UNREAD};
use lunarlight_problem::{Code, Explain, Problem};

use crate::{Kind, Unwritable};

/// What it means that a document asks for what is never done.
const REFUSED: &str = "The file asks for something that is never done for a file from elsewhere, so nothing in it was read.";

/// What it means that a document passes a limit.
const LARGER: &str = file::larger(Held::Read);

/// A text refused for this reason, explained without the place: an
/// [`Error`](crate::Error) is explained so, with the line it names as the
/// detail.
impl Explain for Kind {
    fn explain(&self, code: Code) -> Problem {
        let (means, todo) = match self {
            Kind::Doctype => (
                REFUSED,
                "Remove the document type from the file, and write out what its entities stand for.",
            ),
            Kind::Entity => (
                REFUSED,
                "Write the character itself, or as a number such as &#160;, in place of the entity.",
            ),
            Kind::TooDeep { .. } | Kind::TooLong { .. } => (LARGER, SPLIT),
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

/// The text to be written comes from the caller, not from a file, so what
/// to do is the caller's.
impl Explain for Unwritable {
    fn explain(&self, code: Code) -> Problem {
        Problem::new(
            code,
            "The text cannot be written as XML.",
            "It holds a control character that XML cannot hold in any spelling, so nothing was written.",
            "Remove or replace the character before the text is written.",
        )
        .with_detail(&self.to_string())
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
    fn the_shared_sentences_are_written_as_they_always_are() {
        let unread = explained("<a></b>");
        assert_eq!(unread.means(), "Nothing in the file was read.");
        assert_eq!(
            unread.todo(),
            "Check the file at that line, or ask for a copy that is whole."
        );
        let larger = explained("<a><b><c/></b></a>");
        assert_eq!(
            larger.means(),
            "The file is larger in one place than this application reads."
        );
        assert_eq!(
            larger.todo(),
            "Check that it is the file you meant, and split it if it is."
        );
    }

    #[test]
    fn a_character_that_cannot_be_written_is_the_caller_s_to_replace() {
        let unwritable = crate::Escape::new()
            .text("Bell\u{7}")
            .expect_err("it is refused");
        let problem = unwritable.explain(NO_XML);
        assert_eq!(problem.code(), NO_XML);
        assert_eq!(problem.what(), "The text cannot be written as XML.");
        assert!(problem.means().starts_with("It holds a control character"));
        assert!(problem.todo().starts_with("Remove or replace"));
        assert_eq!(
            problem.detail(),
            Some("U+0007 at byte 4 is a character XML cannot hold")
        );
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
