//! A language tag that cannot be used, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::TagError;

/// What it means that a text is not a language tag.
const UNREAD: &str = "No language can be read from it.";

impl Explain for TagError {
    fn explain(&self, code: Code) -> Problem {
        let (means, todo) = match self {
            Self::TooLong => (UNREAD, "Use a shorter tag, such as nl or nl-BE."),
            Self::NotUtf8 => (UNREAD, "Send the tag as UTF-8 text, such as nl or nl-BE."),
            Self::Malformed { .. } => (
                UNREAD,
                "Write the tag with hyphens between its parts, such as nl or nl-BE.",
            ),
            Self::Repeated { .. } => (UNREAD, "Leave one of the two out."),
            Self::Unregistered { .. } => (
                "The tag is written as one, and names something that does not exist.",
                "Check the spelling of that part of the tag.",
            ),
            Self::Unspellable { .. } => (
                "The language tag and the other system cannot say the same thing.",
                "Leave that part out, or keep the language as a tag.",
            ),
            Self::NoLikelySubtags { .. } => (
                "Nothing is known of how or where the language is written.",
                "Write the tag with its script and region, such as sr-Latn-RS.",
            ),
        };
        Problem::new(code, "The language tag cannot be used.", means, todo)
            .with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use crate::Tag;

    use super::*;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        NO_LANGUAGE = "ACME-1" { status: 400, title: "No language", docs: "Use another tag." }
    }

    #[test]
    fn each_error_says_what_it_means_and_what_to_do() {
        let long = "a".repeat(129);
        let explained = [
            (
                long.as_str(),
                "the language tag is longer than 128 bytes",
                UNREAD,
                "Use a shorter tag, such as nl or nl-BE.",
            ),
            (
                "nl_BE",
                "\"nl_BE\" cannot be where it is in a language tag",
                UNREAD,
                "Write the tag with hyphens between its parts, such as nl or nl-BE.",
            ),
            (
                "de-1996-1996",
                "\"1996\" is in the language tag twice",
                UNREAD,
                "Leave one of the two out.",
            ),
            (
                "en-UK",
                "\"UK\" is not in the registry of language subtags",
                "The tag is written as one, and names something that does not exist.",
                "Check the spelling of that part of the tag.",
            ),
        ];
        for (text, detail, means, todo) in explained {
            let error = text
                .parse()
                .and_then(|tag: Tag| tag.validate())
                .unwrap_err();
            let problem = error.explain(NO_LANGUAGE);
            assert_eq!(problem.code(), NO_LANGUAGE);
            assert_eq!(problem.what(), "The language tag cannot be used.");
            assert_eq!(problem.detail(), Some(detail));
            assert_eq!(problem.means(), means);
            assert_eq!(problem.todo(), todo);
        }
    }

    #[test]
    fn bytes_that_are_not_text_say_so() {
        let error = Tag::from_bytes(b"nl-\xffBE").unwrap_err();
        let problem = error.explain(NO_LANGUAGE);
        assert_eq!(problem.detail(), Some("the language tag is not UTF-8"));
        assert_eq!(problem.means(), UNREAD);
        assert_eq!(
            problem.todo(),
            "Send the tag as UTF-8 text, such as nl or nl-BE."
        );
    }

    #[test]
    fn a_language_nothing_is_known_of_says_so() {
        let error = "qaa".parse::<Tag>().unwrap().maximize().unwrap_err();
        let problem = error.explain(NO_LANGUAGE);
        assert_eq!(problem.what(), "The language tag cannot be used.");
        assert_eq!(
            problem.detail(),
            Some("no script or region is known to be likely for \"qaa\"")
        );
        assert_eq!(
            problem.means(),
            "Nothing is known of how or where the language is written."
        );
        assert_eq!(
            problem.todo(),
            "Write the tag with its script and region, such as sr-Latn-RS."
        );
    }

    #[test]
    fn a_tag_without_a_spelling_says_so() {
        let error = crate::Spelling::Posix.read("de_DE@euro").unwrap_err();
        let problem = error.explain(NO_LANGUAGE);
        assert_eq!(problem.what(), "The language tag cannot be used.");
        assert_eq!(
            problem.detail(),
            Some("\"euro\" cannot be said both in a language tag and in that spelling")
        );
        assert_eq!(
            problem.means(),
            "The language tag and the other system cannot say the same thing."
        );
        assert_eq!(
            problem.todo(),
            "Leave that part out, or keep the language as a tag."
        );
    }
}
