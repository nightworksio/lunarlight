//! A document that cannot be read, explained.

use lunarlight_problem::file::{Held, said};
use lunarlight_problem::{Code, Explain, Problem};

use crate::{Kind, Unwritable, messages};

/// A text refused for this reason, explained without the place: an
/// [`Error`](crate::Error) is explained so, with the line it names as the
/// detail.
impl Explain for Kind {
    fn explain(&self, code: Code) -> Problem {
        let (means, todo) = match self {
            Kind::Doctype => (
                messages::explained_read_refused(),
                messages::explained_read_doctype(),
            ),
            Kind::Entity => (
                messages::explained_read_refused(),
                messages::explained_read_entity(),
            ),
            Kind::TooDeep { .. } | Kind::TooLong { .. } | Kind::TooMany { .. } => {
                (said::larger(Held::Read), said::split())
            }
            Kind::Syntax
            | Kind::Character
            | Kind::DuplicateAttribute
            | Kind::Mismatched
            | Kind::Unclosed
            | Kind::NoRoot
            | Kind::SecondRoot
            | Kind::OutsideRoot => (said::unread(), said::repair()),
        };
        Problem::saying(code, &messages::explained_read_what(), &means, &todo).detailed(self)
    }
}

/// The text to be written comes from the caller, not from a file, so what
/// to do is the caller's.
impl Explain for Unwritable {
    fn explain(&self, code: Code) -> Problem {
        Problem::saying(
            code,
            &messages::explained_write_what(),
            &messages::explained_write_means(),
            &messages::explained_write_todo(),
        )
        .detailed(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const REFUSED: &str = "The file asks for something that is never done for a file from elsewhere, so nothing in it was read.";
    const REPAIR: &str = "Check the file at that line, or ask for a copy that is whole.";
    const UNREAD: &str = "Nothing in the file was read.";
    const LARGER: &str = "The file is larger in one place than this application reads.";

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
    fn too_many_nodes_is_a_file_larger_than_is_read() {
        let error = crate::parse("<a/>", crate::Options::new(2).nodes(0));
        let problem = error.expect_err("it is refused").explain(NO_XML);
        assert_eq!(problem.means(), LARGER);
        assert!(problem.todo().starts_with("Check that it is"));
        assert_eq!(
            problem.detail(),
            Some("line 1: a document holds more than 0 nodes")
        );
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
        assert_eq!(
            lunarlight_said::Says::said(&unwritable).json(),
            r#"{"id":"xml.unwritable","arguments":{"character":"U+0007","at":4}}"#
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
