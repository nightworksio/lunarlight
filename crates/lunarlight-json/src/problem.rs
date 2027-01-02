//! A document that cannot be read, an edit that cannot be made, or a value
//! that has no canonical form, explained.

use lunarlight_problem::file::{Held, said};
use lunarlight_problem::{Code, Explain, Problem};

use crate::rpc::{Flaw, Invalid};
use crate::{Kind, PointerError, PointerKind, messages};

/// A text refused for this reason, explained without the place: an
/// [`Error`](crate::Error) is explained so, with the line it names as the
/// detail.
///
/// An edit is held to the limits a document is, so what passes one is larger
/// than is read or written. Where an object has a key twice and each is asked
/// for once, nothing was taken from it, as readers differ on which of the two
/// values they take; and where a value has no canonical form, whatever was to
/// hash or sign it did not, rather than over other bytes than another party
/// would.
impl Explain for Kind {
    fn explain(&self, code: Code) -> Problem {
        let unchanged = |todo| {
            (
                messages::explained_unchanged_what(),
                said::unchanged(),
                todo,
            )
        };
        let (what, means, todo) = match self {
            Kind::End
            | Kind::Unexpected
            | Kind::Number
            | Kind::Escape
            | Kind::Surrogate
            | Kind::Control
            | Kind::Trailing => (
                messages::explained_unread_what(),
                said::unread(),
                said::repair(),
            ),
            Kind::TooLarge { .. } | Kind::TooDeep { .. } => (
                messages::explained_larger_what(),
                said::larger(Held::ReadAndWritten),
                said::split(),
            ),
            Kind::NoPath | Kind::Mismatch => unchanged(messages::explained_unchanged_todo_path()),
            Kind::KeyExists => unchanged(messages::explained_unchanged_todo_key_exists()),
            Kind::DuplicateKey => unchanged(messages::explained_unchanged_todo_duplicate_key()),
            Kind::Spelling => unchanged(messages::explained_unchanged_todo_spelling()),
            Kind::Range => unchanged(messages::explained_unchanged_todo_range()),
            Kind::TooWide { .. } => unchanged(messages::explained_unchanged_todo_too_wide()),
            Kind::Repeated => (
                messages::explained_repeated_what(),
                messages::explained_repeated_means(),
                messages::explained_repeated_todo(),
            ),
            Kind::NotAnObject => (
                messages::explained_not_an_object_what(),
                said::unread(),
                messages::explained_not_an_object_todo(),
            ),
            Kind::Overflow | Kind::Inexact => (
                messages::explained_uncanonical_what(),
                messages::explained_uncanonical_means(),
                messages::explained_uncanonical_todo(),
            ),
        };
        Problem::saying(code, &what, &means, &todo).detailed(self)
    }
}

/// A pointer past the limits is held to the document's own, since it
/// cannot name a value deeper or longer than one that is read; one that is
/// written wrongly is its writer's to correct.
impl Explain for PointerError {
    fn explain(&self, code: Code) -> Problem {
        let (what, todo) = match self.reason() {
            PointerKind::TooLong | PointerKind::TooDeep => (
                messages::explained_pointer_larger_what(),
                messages::explained_pointer_larger_todo(),
            ),
            PointerKind::Rooted | PointerKind::Escape => (
                messages::explained_pointer_unread_what(),
                messages::explained_pointer_unread_todo(),
            ),
        };
        Problem::saying(code, &what, &messages::explained_pointer_means(), &todo).detailed(self)
    }
}

/// An envelope refused for its flaw, with what is wrong and where as the
/// detail, as the error words it: never what the envelope says. It is refused
/// whole, so no call it asks for is made and no answer is taken from it.
impl Explain for Invalid<'_> {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self.reason() {
            Flaw::NotAnObject => messages::explained_envelope_todo_not_an_object(),
            Flaw::Repeated => messages::explained_envelope_todo_repeated(),
            Flaw::Version => messages::explained_envelope_todo_version(),
            Flaw::Method => messages::explained_envelope_todo_method(),
            Flaw::Params => messages::explained_envelope_todo_params(),
            Flaw::Id => messages::explained_envelope_todo_id(),
            Flaw::Outcome => messages::explained_envelope_todo_outcome(),
            Flaw::Error => messages::explained_envelope_todo_error(),
            Flaw::Empty => messages::explained_envelope_todo_empty(),
        };
        let (what, means) = (
            messages::explained_envelope_what(),
            messages::explained_envelope_means(),
        );
        Problem::saying(code, &what, &means, &todo).detailed(self)
    }
}

/// A stranger's text that was not read through serde: as the bounded
/// reader's error explains itself where it refused the text, and where
/// serde did not read it, by the line and column it stopped at, never by
/// what the text holds there, which may be a credential.
#[cfg(feature = "serde")]
impl Explain for crate::strict::ReadError {
    fn explain(&self, code: Code) -> Problem {
        match self {
            Self::Json(error) => error.explain(code),
            Self::Unfit { .. } => Problem::saying(
                code,
                &messages::explained_unfit_what(),
                &said::unread(),
                &messages::explained_unfit_todo(),
            )
            .detailed(self),
        }
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_said::Said;

    use super::*;
    use crate::rpc::Version;
    use crate::{Edits, Error, Integers, Limits, New, Options, Pointer, Step, parse};

    const LARGER: &str = "The file is larger in one place than this application reads or writes.";
    const UNCHANGED: &str = "The file was left as it was.";
    const UNREAD: &str = "Nothing in the file was read.";
    const UNCANONICAL: &str = "The JSON has no canonical form.";
    const UNSIGNED: &str = "Nothing was hashed or signed.";
    const TWICE: &str = "Nothing was read, hashed or signed from it.";

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        NO_FILE = "ACME-1" { status: 422, title: "No file", docs: "Send another file." }
    }

    fn refused(text: &str) -> Error {
        parse(text, &Options::new()).expect_err("it is refused")
    }

    #[test]
    fn a_text_that_is_not_json_says_nothing_was_read() {
        for text in [
            "",
            "[1,]",
            "01",
            r#""\x""#,
            r#""\udc00""#,
            "\"\u{1}\"",
            "1 2",
        ] {
            let problem = refused(text).explain(NO_FILE);
            assert_eq!(problem.what(), "The JSON cannot be read.", "{text}");
            assert_eq!(problem.means(), UNREAD, "{text}");
            assert!(problem.todo().starts_with("Check the file"), "{text}");
        }
    }

    #[test]
    fn each_kind_says_what_it_means_and_what_to_do() {
        let document = parse(r#"{"a": [1], "b": 2, "b": 3}"#, &Options::new()).expect("JSON");
        let mut overlapping = Edits::new();
        overlapping.replace(0..2, "");
        overlapping.replace(1..1, "");
        let cases = [
            (
                parse(
                    "[]",
                    &Options::new().limits(Limits::default().bytes(1).depth(1)),
                )
                .expect_err("too large"),
                "The JSON is larger than this application takes.",
                LARGER,
                "Check that it is",
            ),
            (
                parse(
                    "[[]]",
                    &Options::new().limits(Limits::default().bytes(9).depth(1)),
                )
                .expect_err("too deep"),
                "The JSON is larger than this application takes.",
                LARGER,
                "Check that it is",
            ),
            (
                document
                    .set(&[Step::Key("c")], &New::Null)
                    .expect_err("no path"),
                "The JSON cannot be changed.",
                UNCHANGED,
                "Name a value",
            ),
            (
                document
                    .set(&[Step::Index(0)], &New::Null)
                    .expect_err("mismatch"),
                "The JSON cannot be changed.",
                UNCHANGED,
                "Name a value",
            ),
            (
                document.insert(&[], "a", &New::Null).expect_err("exists"),
                "The JSON cannot be changed.",
                UNCHANGED,
                "Choose a key",
            ),
            (
                document.rename(&[Step::Key("b")], "c").expect_err("twice"),
                "The JSON cannot be changed.",
                UNCHANGED,
                "Take out the other",
            ),
            (
                document
                    .set(&[Step::Key("a")], &New::Raw("01"))
                    .expect_err("spelling"),
                "The JSON cannot be changed.",
                UNCHANGED,
                "Spell the number",
            ),
            (
                crate::Indent::spaces(17).expect_err("too wide"),
                "The JSON cannot be changed.",
                UNCHANGED,
                "Indent each level",
            ),
            (
                overlapping.apply("ab").expect_err("overlap"),
                "The JSON cannot be changed.",
                UNCHANGED,
                "Apply the edits",
            ),
        ];
        says(cases);
    }

    #[test]
    fn a_value_with_no_canonical_form_says_what_to_write() {
        let canonical = |text: &str| {
            parse(text, &Options::new())
                .expect("JSON")
                .canonical(Integers::Exact)
                .expect_err("no canonical form")
        };
        says([
            (
                canonical(r#"{"a": 1, "a": 2}"#),
                "An object in the JSON has a key more than once.",
                TWICE,
                "Give each member",
            ),
            (
                canonical("1e400"),
                UNCANONICAL,
                UNSIGNED,
                "Write the number",
            ),
            (
                canonical("9007199254740993"),
                UNCANONICAL,
                UNSIGNED,
                "Write the number",
            ),
        ]);
    }

    #[test]
    fn a_text_read_with_a_key_twice_says_nothing_was_taken_from_it() {
        let twice = crate::parse_unique(r#"{"a": {"b": 1, "b": 2}}"#, &Options::new())
            .expect_err("a key twice");
        says([(
            twice,
            "An object in the JSON has a key more than once.",
            TWICE,
            "Give each member",
        )]);
    }

    /// Each error explains itself as its line says: what went wrong, what
    /// it means, and the start of what to do.
    #[test]
    fn bytes_that_hold_no_object_say_nothing_was_read() {
        let error = crate::parse_object(b"[1]", &Options::new()).expect_err("no object");
        says([(
            error,
            "The JSON is not an object.",
            UNREAD,
            "Send one JSON object",
        )]);
    }

    fn says<'a>(cases: impl IntoIterator<Item = (Error, &'a str, &'a str, &'a str)>) {
        for (error, what, means, todo) in cases {
            let problem = error.explain(NO_FILE);
            assert_eq!(problem.code(), NO_FILE);
            assert_eq!(problem.what(), what, "{error}");
            assert_eq!(problem.means(), means, "{error}");
            assert!(problem.todo().starts_with(todo), "{error}");
            assert!(problem.said().is_some() && problem.detail_said().is_some());
        }
    }

    #[test]
    fn the_shared_sentences_are_written_as_they_always_are() {
        let unread = refused("[1,]").explain(NO_FILE);
        assert_eq!(unread.means(), "Nothing in the file was read.");
        assert_eq!(
            unread.todo(),
            "Check the file at that line, or ask for a copy that is whole."
        );
        let options = Options::new().limits(Limits::default().bytes(1).depth(1));
        let larger = parse("[]", &options)
            .expect_err("too large")
            .explain(NO_FILE);
        assert_eq!(
            larger.means(),
            "The file is larger in one place than this application reads or writes."
        );
        assert_eq!(
            larger.todo(),
            "Check that it is the file you meant, and split it if it is."
        );
        let document = parse("{}", &Options::new()).expect("JSON");
        let unchanged = document.set(&[Step::Key("c")], &New::Null);
        let unchanged = unchanged.expect_err("no path").explain(NO_FILE);
        assert_eq!(unchanged.means(), "The file was left as it was.");
        let document = parse("[1e400]", &Options::new()).expect("JSON");
        let uncanonical = document.canonical(Integers::Rounded);
        let uncanonical = uncanonical.expect_err("overflow").explain(NO_FILE);
        assert_eq!(uncanonical.what(), "The JSON has no canonical form.");
        assert_eq!(uncanonical.means(), "Nothing was hashed or signed.");
    }

    #[cfg(feature = "serde")]
    #[test]
    fn a_text_not_read_through_serde_is_explained_without_the_text() {
        use crate::strict::{Mark, unique};

        let twice = r#"{"s3cret":1,"s3cret":2}"#;
        let own = crate::parse_unique(twice, &Options::new()).expect_err("a key twice");
        let own = own.explain(NO_FILE);
        let refused = unique::<serde_json::Value>(twice, Limits::default(), Mark::Refused);
        let problem = refused.expect_err("a key twice").explain(NO_FILE);
        assert_eq!(problem.code(), NO_FILE);
        assert_eq!(
            (problem.what(), problem.means(), problem.todo()),
            (own.what(), own.means(), own.todo())
        );
        assert_eq!(
            problem.what(),
            "An object in the JSON has a key more than once."
        );
        assert_eq!(
            problem.detail(),
            Some("line 1: an object has a key more than once")
        );

        let unfit = unique::<Vec<u64>>("[1,\n\"s3cret\"]", Limits::default(), Mark::Refused);
        let unfit = unfit.expect_err("a string is no number");
        let problem = unfit.explain(NO_FILE);
        assert_eq!(problem.code(), NO_FILE);
        assert_eq!(
            problem.what(),
            "The JSON is not what this application reads."
        );
        assert_eq!(problem.means(), "Nothing in the file was read.");
        assert_eq!(
            problem.todo(),
            "Send the members the application asks for, each of the kind it reads."
        );
        assert!(problem.said().is_some());
        assert_eq!(
            problem.detail_said().map(Said::id),
            Some("json.placed.unfit")
        );
        let detail = problem.detail().expect("where serde stopped");
        assert_eq!(detail, unfit.to_string());
        assert!(detail.starts_with("line 2, column "), "{detail}");
        assert!(
            detail.ends_with(": the JSON is not what is read"),
            "{detail}"
        );
        assert!(!format!("{problem:?} {problem}").contains("s3cret"));
    }

    #[test]
    fn the_detail_is_the_line_and_the_kind() {
        let problem = refused("{\n\"a\" 1}").explain(NO_FILE);
        assert_eq!(
            problem.detail(),
            Some("line 2: a character stands where JSON allows none")
        );
    }

    #[test]
    fn a_pointer_past_the_limits_or_written_wrongly_says_which() {
        for (text, what, todo, detail) in [
            (
                "/a/b/c",
                "The JSON Pointer is larger than this application takes.",
                "Name a value nearer the document's root, or raise the limits.",
                "the pointer is deeper than is read, at byte 4",
            ),
            (
                "/abcdefghi",
                "The JSON Pointer is larger than this application takes.",
                "Name a value nearer the document's root, or raise the limits.",
                "the pointer is longer than is read, at byte 8",
            ),
            (
                "a",
                "The JSON Pointer could not be read.",
                "Write it from `/`, with a `~` in a key as `~0` and a `/` as `~1`.",
                "a pointer is empty or starts with `/`, at byte 0",
            ),
            (
                "/~2",
                "The JSON Pointer could not be read.",
                "Write it from `/`, with a `~` in a key as `~0` and a `/` as `~1`.",
                "a `~` in a pointer is written `~0`, and a `/` in a token `~1`, at byte 1",
            ),
        ] {
            let refused =
                Pointer::parse_within(text, &Limits::default().bytes(8).depth(2)).unwrap_err();
            let problem = refused.explain(NO_FILE);
            assert_eq!(problem.code(), NO_FILE, "{text}");
            assert_eq!(problem.what(), what, "{text}");
            assert_eq!(
                problem.means(),
                "Nothing is found, read or changed by it.",
                "{text}"
            );
            assert_eq!(problem.todo(), todo, "{text}");
            assert_eq!(problem.detail(), Some(detail), "{text}");
            assert!(problem.said().is_some(), "{text}");
            assert_eq!(
                problem.detail_said().map(Said::id),
                Some("said.joined.at_byte"),
                "{text}"
            );
        }
    }

    #[test]
    fn an_envelope_that_is_no_json_rpc_one_says_what_to_write() {
        for (flaw, todo) in [
            (
                Flaw::NotAnObject,
                "Send each request or answer as one JSON object.",
            ),
            (
                Flaw::Repeated,
                "Give each member of the envelope a key of its own.",
            ),
            (
                Flaw::Version,
                "Write the version as \"jsonrpc\": \"2.0\", or leave it out for an envelope of 1.0.",
            ),
            (Flaw::Method, "Name the method as a string."),
            (
                Flaw::Params,
                "Give the parameters as an array, or in 2.0 as an object; a request of 1.0 gives them always.",
            ),
            (Flaw::Id, "Give the id as a string, a number or null."),
            (
                Flaw::Outcome,
                "Answer with a result or an error, and never both.",
            ),
            (
                Flaw::Error,
                "Give the error as an object with an integer code and a string message.",
            ),
            (Flaw::Empty, "Send a batch of one envelope or more."),
        ] {
            let invalid = Invalid::new(flaw, 7, Version::Two, None);
            let problem = invalid.explain(NO_FILE);
            assert_eq!(problem.code(), NO_FILE);
            assert_eq!(problem.what(), "The JSON-RPC envelope cannot be read.");
            assert_eq!(problem.means(), "Nothing was called or answered by it.");
            assert_eq!(problem.todo(), todo, "{flaw:?}");
            let detail = format!("the envelope is no JSON-RPC one: {flaw}, at byte 7");
            assert_eq!(problem.detail(), Some(detail.as_str()));
            assert!(problem.said().is_some(), "{flaw:?}");
            assert_eq!(
                problem.detail_said().map(Said::id),
                Some("json.placed.envelope"),
                "{flaw:?}"
            );
        }
    }
}
