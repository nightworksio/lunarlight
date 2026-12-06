//! A document that cannot be read, or a value that cannot be written,
//! explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::{Error, Kind};

/// What it means that a document or its front matter cannot be read.
const UNREAD: &str = "Nothing in the file was read.";

/// What it means that a document passes a limit.
const LARGER: &str = "The file is larger in one place than this application reads.";

/// What it means that a value was not written.
const UNWRITTEN: &str = "The file was left as it was.";

impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = match self.kind() {
            Kind::Syntax => (
                "The MDX cannot be read.",
                UNREAD,
                "Close the JSX tag, the expression or the import at that line, or escape the `<` or `{` that starts it.",
            ),
            Kind::Crossing => (
                "The MDX cannot be read.",
                UNREAD,
                "Close the JSX element on the same side of the link's bracket as it opens, or move a bracket, backtick or brace out of its attribute values.",
            ),
            Kind::FrontMatter => (
                "The front matter cannot be read.",
                UNREAD,
                "Check the front matter at that line, or ask for a copy that is whole.",
            ),
            Kind::TooLarge { .. } | Kind::TooDeep { .. } => (
                "The document cannot be read.",
                LARGER,
                "Check that it is the file you meant, and split it if it is.",
            ),
            Kind::NoField | Kind::DuplicateField => (
                "The field cannot be changed.",
                UNWRITTEN,
                "Name a field the front matter has once, by every key that leads to it.",
            ),
            Kind::Unwritable => (
                "The field cannot be changed.",
                UNWRITTEN,
                "Change the value by hand, or write the front matter in another style.",
            ),
        };
        Problem::new(code, what, means, todo).with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{FrontMatter, Limits, Options, parse};

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        NO_PAGE = "ACME-1" { status: 422, title: "No page", docs: "Send another file." }
    }

    fn error(text: &str, options: &Options) -> Error {
        parse(text, options).expect_err("it is refused")
    }

    fn set(text: &str, path: &[&str], value: &str) -> Error {
        let front = FrontMatter::find(text).expect("it has front matter");
        front
            .set(text, path, value, Limits::default())
            .expect_err("it is refused")
    }

    #[test]
    fn each_kind_says_what_it_means_and_what_to_do() {
        let mdx = Options::new().mdx();
        let tiny = Options::new().limits(Limits::new(1, 1));
        let cases = [
            (
                error("<X>\n", &mdx),
                "The MDX cannot be read.",
                UNREAD,
                "Close the JSX tag",
            ),
            (
                error("[<X>a](b)</X>\n", &mdx),
                "The MDX cannot be read.",
                UNREAD,
                "Close the JSX element",
            ),
            (
                FrontMatter::find("---\na: [\n---\n")
                    .expect("it has front matter")
                    .fields("---\na: [\n---\n", Limits::default())
                    .expect_err("it is refused"),
                "The front matter cannot be read.",
                UNREAD,
                "Check the front matter",
            ),
            (
                error("ab", &tiny),
                "The document cannot be read.",
                LARGER,
                "Check that it is",
            ),
            (
                error("a", &Options::new().limits(Limits::new(9, 0))),
                "The document cannot be read.",
                LARGER,
                "Check that it is",
            ),
            (
                set("---\na: b\n---\n", &["c"], "d"),
                "The field cannot be changed.",
                UNWRITTEN,
                "Name a field",
            ),
            (
                set("---\na: b\na: c\n---\n", &["a"], "d"),
                "The field cannot be changed.",
                UNWRITTEN,
                "Name a field",
            ),
            (
                FrontMatter::find("---\na: b\n---\n")
                    .expect("it has front matter")
                    .set("---\na: b\n---\n", &["a"], "cd", Limits::new(4, 2))
                    .expect_err("it is refused"),
                "The field cannot be changed.",
                UNWRITTEN,
                "Change the value by hand",
            ),
        ];
        for (error, what, means, todo) in cases {
            let problem = error.explain(NO_PAGE);
            assert_eq!(problem.code(), NO_PAGE);
            assert_eq!(problem.what(), what, "{error}");
            assert_eq!(problem.means(), means, "{error}");
            assert!(problem.todo().starts_with(todo), "{error}");
        }
    }

    #[test]
    fn the_detail_is_the_line_the_kind_and_the_rule() {
        let problem = error("a\n\n<X>\n", &Options::new().mdx()).explain(NO_PAGE);
        assert_eq!(
            problem.detail(),
            Some("line 4: the MDX is not whole (end-tag-mismatch)")
        );
    }
}
