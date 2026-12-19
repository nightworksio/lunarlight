//! A document that cannot be read, or a value that cannot be written,
//! explained.

use lunarlight_problem::file::{self, Held, SPLIT, UNCHANGED, UNREAD};
use lunarlight_problem::{Code, Explain, Problem};

use crate::{Error, Kind};

/// What it means that a document passes a limit.
const LARGER: &str = file::larger(Held::Read);

impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = match self.reason() {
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
            Kind::OpenBlock => (
                "The document cannot be read.",
                UNREAD,
                "Close the code block or the HTML block before the list item at that line, or indent the item so that it is within the block.",
            ),
            Kind::LooseUnderline => (
                "The document cannot be read.",
                UNREAD,
                "Put a blank line after the line of `=` or `-` at that line, or take the line out.",
            ),
            Kind::UnendedTable => (
                "The document cannot be read.",
                UNREAD,
                "Put a blank line between the table and the block quote, list item or footnote at that line.",
            ),
            Kind::FrontMatter => (
                "The front matter cannot be read.",
                UNREAD,
                "Check the front matter at that line, or ask for a copy that is whole.",
            ),
            // `lunarlight-yaml` says what each of its refusals means, and the
            // detail says where in the document it is.
            #[cfg(feature = "parse")]
            Kind::Yaml(kind) => return kind.explain(code).with_detail(&self.to_string()),
            Kind::TooLarge { .. } | Kind::TooDeep { .. } => {
                ("The document cannot be read.", LARGER, SPLIT)
            }
            Kind::NoField => (
                "The field cannot be changed.",
                UNCHANGED,
                "Name a field the front matter has, by every key that leads to it.",
            ),
            Kind::Unwritable => (
                "The field cannot be changed.",
                UNCHANGED,
                "Change the value by hand, or write the front matter in another style.",
            ),
            Kind::TooNarrow { .. } => (
                "The text cannot be cut into parts that each fit.",
                "A piece of it that is never cut, such as a link, is longer than one part may be.",
                "Shorten the link, the code block's language or the character at that line, or allow longer parts.",
            ),
        };
        Problem::new(code, what, means, todo).with_detail(&self.to_string())
    }
}

/// A profile held to a target's own and refused: the fault says where it
/// writes the target's markup otherwise.
#[cfg(feature = "parse")]
impl Explain for crate::chat::Fault {
    fn explain(&self, code: Code) -> Problem {
        Problem::new(
            code,
            "The profile cannot write for that target.",
            "It writes the target's markup otherwise than the target's own profile does, so a message could hold markup it was not meant to.",
            "Start from the target's own profile, and change only what it keeps the same.",
        )
        .with_detail(&self.to_string())
    }
}

#[cfg(test)]
#[cfg(feature = "parse")]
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
            .set(text, path, value, &Options::new())
            .expect_err("it is refused")
    }

    #[test]
    fn each_kind_says_what_it_means_and_what_to_do() {
        let mdx = Options::new().mdx();
        let tiny = Options::new().limits(Limits::default().bytes(1).depth(1));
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
                error("1. ~~~\n-", &Options::new()),
                "The document cannot be read.",
                UNREAD,
                "Close the code block or the HTML block before the list item",
            ),
            (
                error("[a]: b\n---\ntext\n---", &Options::new()),
                "The document cannot be read.",
                UNREAD,
                "Put a blank line after the line of `=` or `-`",
            ),
            (
                error("a\n-|\n><", &Options::new().gfm()),
                "The document cannot be read.",
                UNREAD,
                "Put a blank line between the table and the block quote",
            ),
            (
                FrontMatter::find("---\na: [\n---\n")
                    .expect("it has front matter")
                    .fields("---\na: [\n---\n", &Options::new())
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
                error(
                    "a",
                    &Options::new().limits(Limits::default().bytes(9).depth(0)),
                ),
                "The document cannot be read.",
                LARGER,
                "Check that it is",
            ),
            (
                set("---\na: b\n---\n", &["c"], "d"),
                "The field cannot be changed.",
                UNCHANGED,
                "Name a field",
            ),
            (
                FrontMatter::find("---\na: b\n---\n")
                    .expect("it has front matter")
                    .set(
                        "---\na: b\n---\n",
                        &["a"],
                        "cd",
                        &Options::new().limits(Limits::default().bytes(4).depth(2)),
                    )
                    .expect_err("it is refused"),
                "The field cannot be changed.",
                UNCHANGED,
                "Change the value by hand",
            ),
        ];
        let narrow =
            crate::chat::Profile::new(crate::chat::Escape::Neutral, crate::chat::Links::Spelled)
                .length(crate::chat::Measure::Chars, 8)
                .chunk("[x](https://example.org/a-long-way)")
                .expect_err("it is refused");
        let cases = cases.into_iter().chain([(
            narrow,
            "The text cannot be cut into parts that each fit.",
            "A piece of it that is never cut, such as a link, is longer than one part may be.",
            "Shorten the link",
        )]);
        for (error, what, means, todo) in cases {
            let problem = error.explain(NO_PAGE);
            assert_eq!(problem.code(), NO_PAGE);
            assert_eq!(problem.what(), what, "{error}");
            assert_eq!(problem.means(), means, "{error}");
            assert!(problem.todo().starts_with(todo), "{error}");
        }
    }

    #[test]
    fn a_profile_that_is_not_held_says_where_it_writes_otherwise() {
        for fault in crate::chat::Fault::ALL {
            let problem = fault.explain(NO_PAGE);
            assert_eq!(problem.code(), NO_PAGE);
            assert_eq!(problem.what(), "The profile cannot write for that target.");
            assert!(problem.means().starts_with("It writes the target's markup"));
            assert!(problem.todo().starts_with("Start from the target's own"));
            assert_eq!(problem.detail(), Some(fault.to_string().as_str()));
        }
    }

    #[test]
    fn the_shared_sentences_are_written_as_they_always_are() {
        let unread = error("<X>\n", &Options::new().mdx()).explain(NO_PAGE);
        assert_eq!(unread.means(), "Nothing in the file was read.");
        let tiny = Options::new().limits(Limits::default().bytes(1).depth(1));
        let larger = error("ab", &tiny).explain(NO_PAGE);
        assert_eq!(
            larger.means(),
            "The file is larger in one place than this application reads."
        );
        assert_eq!(
            larger.todo(),
            "Check that it is the file you meant, and split it if it is."
        );
        let unchanged = set("---\na: b\n---\n", &["c"], "d").explain(NO_PAGE);
        assert_eq!(unchanged.means(), "The file was left as it was.");
    }

    #[test]
    fn a_refusal_of_yaml_is_explained_as_yaml_explains_it_with_its_line() {
        let error = set("---\na: b\na: c\n---\n", &["a"], "d");
        assert_eq!(
            error.reason(),
            Kind::Yaml(lunarlight_yaml::Kind::DuplicateKey)
        );
        let problem = error.explain(NO_PAGE);
        let yaml = lunarlight_yaml::Kind::DuplicateKey.explain(NO_PAGE);
        assert_eq!(
            (problem.what(), problem.means(), problem.todo()),
            (yaml.what(), yaml.means(), yaml.todo())
        );
        assert_eq!(problem.detail(), Some("line 3: a mapping has a key twice"));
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
