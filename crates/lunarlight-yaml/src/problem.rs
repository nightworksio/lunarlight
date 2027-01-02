//! A text that was not read, explained.

use lunarlight_problem::file::{Held, said};
use lunarlight_problem::{Code, Explain, Problem};

use crate::{Kind, messages};

/// A text refused for this reason, explained without the place: what a
/// component that reads YAML through this crate hands its refusal to, and
/// what an [`Error`](crate::Error) is explained as, with the line it names
/// as the detail.
impl Explain for Kind {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = match self {
            Kind::Syntax => (
                messages::explained_what_syntax(),
                said::unread(),
                said::repair(),
            ),
            Kind::Empty => (
                messages::explained_what_empty(),
                said::unread(),
                messages::explained_todo_empty(),
            ),
            Kind::Documents => (
                messages::explained_what_beyond(),
                said::unread(),
                messages::explained_todo_documents(),
            ),
            Kind::Tag => (
                messages::explained_what_beyond(),
                said::unread(),
                messages::explained_todo_tag(),
            ),
            Kind::MergeKey => (
                messages::explained_what_beyond(),
                said::unread(),
                messages::explained_todo_merge_key(),
            ),
            Kind::Key => (
                messages::explained_what_beyond(),
                said::unread(),
                messages::explained_todo_key(),
            ),
            Kind::DuplicateKey => (
                messages::explained_what_beyond(),
                said::unread(),
                messages::explained_todo_duplicate_key(),
            ),
            Kind::Alias => (
                messages::explained_what_beyond(),
                said::unread(),
                messages::explained_todo_alias(),
            ),
            Kind::Overflow => (
                messages::explained_what_beyond(),
                said::unread(),
                messages::explained_todo_overflow(),
            ),
            Kind::TooLarge { .. }
            | Kind::TooDeep { .. }
            | Kind::TooMany { .. }
            | Kind::TooLong { .. } => (
                messages::explained_what_larger(),
                said::larger(Held::ReadAndWritten),
                said::split(),
            ),
            Kind::NoPath | Kind::Mismatch | Kind::NotScalar => (
                messages::explained_what_no_setting(),
                said::unchanged(),
                messages::explained_todo_no_setting(),
            ),
            Kind::Shared => (
                messages::explained_what_shared(),
                said::unchanged(),
                messages::explained_todo_shared(),
            ),
            Kind::Flow => (
                messages::explained_what_flow(),
                said::unchanged(),
                messages::explained_todo_flow(),
            ),
            Kind::Layout => (
                messages::explained_what_layout(),
                said::unchanged(),
                messages::explained_todo_layout(),
            ),
            Kind::LongKey => (
                messages::explained_what_long_key(),
                said::unchanged(),
                messages::explained_todo_long_key(),
            ),
        };
        Problem::saying(code, &what, &means, &todo).detailed(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Error, Limits, Options, read};

    const BEYOND: &str = "The YAML says more than this application reads.";
    const REPAIR: &str = "Check the file at that line, or ask for a copy that is whole.";
    const SPLIT: &str = "Check that it is the file you meant, and split it if it is.";
    const UNCHANGED: &str = "The file was left as it was.";
    const UNREAD: &str = "Nothing in the file was read.";
    const LARGER: &str = "The file is larger in one place than this application reads or writes.";

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        NO_FILE = "ACME-1" { status: 422, title: "No file", docs: "Send another file." }
    }

    fn refused(text: &str, options: &Options) -> Error {
        read(text, options).expect_err("it is refused")
    }

    /// Holds what each of `cases` is explained as: a text, what it is read
    /// within, the kind it is refused with, and what is said of it.
    fn explained(cases: &[(&str, Options, &str, &str, &str, &str)]) {
        for (text, options, kind, what, means, todo) in cases {
            let error = refused(text, options);
            assert_eq!(error.kind(), *kind, "{text}");
            let problem = error.explain(NO_FILE);
            assert_eq!(problem.code(), NO_FILE);
            assert_eq!(problem.what(), *what, "{text}");
            assert_eq!(problem.means(), *means, "{text}");
            assert_eq!(problem.todo(), *todo, "{text}");
        }
    }

    #[test]
    fn a_text_that_is_not_yaml_or_holds_no_document_says_so() {
        let defaults = Options::new();
        explained(&[
            (
                "[",
                defaults,
                "syntax",
                "The YAML cannot be read.",
                UNREAD,
                REPAIR,
            ),
            (
                "# nothing\n",
                defaults,
                "empty",
                "The YAML holds no document.",
                UNREAD,
                "Check that it is the file you meant: it is empty, or comments alone.",
            ),
        ]);
    }

    #[test]
    fn each_part_of_yaml_that_is_not_read_says_how_to_write_it_instead() {
        let defaults = Options::new();
        explained(&[
            (
                "a\n---\nb\n",
                defaults,
                "documents",
                BEYOND,
                UNREAD,
                "Keep one document in the file: take out every `---` after the first.",
            ),
            (
                "!!str 1",
                defaults,
                "tag",
                BEYOND,
                UNREAD,
                "Take the tag out, and write a value that should be text in quotes.",
            ),
            (
                "a: &a {b: 1}\nc:\n  <<: *a\n",
                defaults,
                "merge_key",
                BEYOND,
                UNREAD,
                "Write the keys out where `<<` merges them in.",
            ),
            (
                "? [a]\n: b\n",
                defaults,
                "key",
                BEYOND,
                UNREAD,
                "Write the key as text: a list, a mapping or an alias cannot be one.",
            ),
            (
                "a: 1\na: 2\n",
                defaults,
                "duplicate_key",
                BEYOND,
                UNREAD,
                "Give each key of a mapping once.",
            ),
            (
                "&a [*a]",
                defaults,
                "alias",
                BEYOND,
                UNREAD,
                "Take out the alias that names the value it is inside.",
            ),
            (
                "9223372036854775808",
                defaults,
                "overflow",
                BEYOND,
                UNREAD,
                "Write the number in quotes, which keeps it as text.",
            ),
        ]);
    }

    #[test]
    fn a_text_past_a_bound_is_larger_than_the_application_takes() {
        let defaults = Options::new();
        let what = "The YAML is larger than this application takes.";
        explained(&[
            (
                "abc",
                defaults.limits(Limits::default().bytes(2).depth(1)),
                "too_large",
                what,
                LARGER,
                SPLIT,
            ),
            (
                "[[]]",
                defaults.limits(Limits::default().bytes(9).depth(1)),
                "too_deep",
                what,
                LARGER,
                SPLIT,
            ),
            (
                "[a, b]",
                defaults.values(2),
                "too_many",
                what,
                LARGER,
                SPLIT,
            ),
            (
                "[&a abcdefg, *a, *a]",
                defaults.limits(Limits::default().bytes(20).depth(1)),
                "too_long",
                what,
                LARGER,
                SPLIT,
            ),
        ]);
    }

    #[test]
    fn an_edit_that_is_refused_leaves_the_file_as_it_was() {
        use crate::{Scalar, Yaml};
        let options = Options::new();
        let missing = "The YAML holds no setting where this application writes one.";
        let cases = [
            ("a: 1\n", "b", "no_path", missing),
            ("a: 1\n", "a.b", "mismatch", missing),
            ("a: [1]\n", "a", "not_scalar", missing),
            (
                "a: &x 1\n",
                "a",
                "shared",
                "The setting is shared with others through an anchor.",
            ),
            (
                "a: {b: 1}\n",
                "a.c",
                "flow",
                "The setting would be added inside braces.",
            ),
        ];
        for (text, path, kind, what) in cases {
            let path: Vec<&str> = path.split('.').collect();
            let mut file = Yaml::read(text, &options).expect("it is read");
            let edited = if kind == "flow" {
                file.put(&path, Scalar::Null)
            } else {
                file.set(&path, Scalar::Null)
            };
            let error = edited.expect_err("it is refused");
            assert_eq!(file.text(), text, "{text}");
            assert_eq!(error.kind(), kind, "{text}");
            let problem = error.explain(NO_FILE);
            assert_eq!(problem.what(), what, "{text}");
            assert_eq!(problem.means(), UNCHANGED, "{text}");
        }
    }

    #[test]
    fn an_item_that_cannot_go_alone_says_what_to_move() {
        let text = "- - a\n  # c\n  - b\n";
        let mut file = crate::Yaml::read(text, &Options::new()).expect("it is read");
        let removed = file.remove_at(&["0"], 0);
        let error = removed.expect_err("the comment has nowhere to stay");
        assert_eq!(error.kind(), "layout");
        let problem = error.explain(NO_FILE);
        assert_eq!(
            problem.what(),
            "The list cannot be changed with its comments as they are."
        );
        assert_eq!(problem.means(), UNCHANGED);
        assert_eq!(
            problem.todo(),
            "Move the comment beside the item to a line of its own, or change the list by hand."
        );
    }

    #[test]
    fn a_key_too_long_to_add_says_to_choose_a_shorter_name() {
        let mut file = crate::Yaml::read("a: 1\n", &Options::new()).expect("it is read");
        let long = "k".repeat(crate::edit::MOST_KEY_CHARS + 1);
        let error = file
            .put(&[long.as_str()], crate::Scalar::Null)
            .expect_err("the key is longer than a reader takes");
        assert_eq!(error.kind(), "long_key");
        assert_eq!(file.text(), "a: 1\n");
        let problem = error.explain(NO_FILE);
        assert_eq!(
            (problem.what(), problem.means(), problem.todo()),
            (
                "The setting's name is too long for YAML to read it as a key.",
                UNCHANGED,
                "Choose a shorter name for the setting.",
            )
        );
    }

    #[test]
    fn the_shared_sentences_are_written_as_they_always_are() {
        let unread = refused("[", &Options::new()).explain(NO_FILE);
        assert_eq!(unread.means(), "Nothing in the file was read.");
        assert_eq!(
            unread.todo(),
            "Check the file at that line, or ask for a copy that is whole."
        );
        let options = Options::new().limits(Limits::default().bytes(2).depth(1));
        let larger = refused("abc", &options).explain(NO_FILE);
        assert_eq!(
            larger.means(),
            "The file is larger in one place than this application reads or writes."
        );
        assert_eq!(
            larger.todo(),
            "Check that it is the file you meant, and split it if it is."
        );
    }

    #[test]
    fn the_detail_is_the_line_and_the_kind() {
        let problem = refused("a: 1\na: 2\n", &Options::new()).explain(NO_FILE);
        assert_eq!(problem.detail(), Some("line 2: a mapping has a key twice"));
    }

    #[test]
    fn a_reason_alone_is_explained_as_its_error_is_with_no_place() {
        let error = refused("a: 1\na: 2\n", &Options::new());
        let alone = error.reason().explain(NO_FILE);
        let placed = error.explain(NO_FILE);
        assert_eq!(
            (alone.what(), alone.means(), alone.todo()),
            (placed.what(), placed.means(), placed.todo())
        );
        assert_eq!(alone.detail(), Some("a mapping has a key twice"));
    }
}
