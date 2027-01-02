//! Rules a redactor cannot be made of, a value it does not read, and a
//! text the gate refused, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::{Leak, RuleError, TooMany};

/// What it means that no redactor was made.
const MEANS: &str = "No redactor was made, so nothing is redacted until the rules are changed.";

/// The error's own sentence is the detail. It carries a marker, a rule's
/// name or a pattern's fault, and never a known value or a byte of a key.
impl Explain for RuleError {
    fn explain(&self, code: Code) -> Problem {
        let (what, todo) = match self {
            Self::Marker { .. } => (
                "The marker cannot stand in place of a credential.".to_owned(),
                "Use one line of text, 3 bytes or more, that does not end the way it or another marker begins, such as [REDACTED].",
            ),
            Self::Pattern { name, .. } => (
                format!("The pattern of the shape {name} cannot be read."),
                "Write the pattern in the syntax the documentation of a shape lists, and prove it with a text it matches.",
            ),
            Self::Known => (
                "The known values are too many or too long to be looked for at once.".to_owned(),
                "Hand over fewer values, and credentials alone.",
            ),
            Self::Replacement => (
                "A text that replaces a known value cannot stand in its place.".to_owned(),
                "Use one line of text, 3 bytes or more, that holds no known value and neither begins nor ends as it or another marker does, such as [GONE].",
            ),
            Self::MarkerKey => (
                "The key markers are drawn with is too short.".to_owned(),
                "Give a key of 32 random bytes or more.",
            ),
        };
        Problem::new(code, what, MEANS, todo).with_detail(&self.to_string())
    }
}

/// The error's own sentence is the detail. It carries the bound and nothing
/// of the value.
impl Explain for TooMany {
    fn explain(&self, code: Code) -> Problem {
        Problem::new(
            code,
            "The value holds more values than a redactor reads.",
            "Nothing of it was redacted, and the marker stands in its place.",
            "Redact a smaller value, or its text, which is read however long it is.",
        )
        .with_detail(&self.to_string())
    }
}

/// It says neither which secret nor where, so it has no detail.
impl Explain for Leak {
    fn explain(&self, code: Code) -> Problem {
        Problem::new(
            code,
            "The text still holds a known secret.",
            "It was not written, so the secret was not handed on.",
            "Find which rule should have removed it, or hand the redactor that secret in the way the text writes it.",
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        NO_RULES = "ACME-1" { status: 500, title: "No redactor", docs: "Change the rules." }
    }

    #[test]
    fn each_rule_that_cannot_be_kept_says_which_and_what_to_change() {
        for (error, what, todo, detail) in [
            (
                RuleError::Marker {
                    marker: "a\nb".to_owned(),
                },
                "The marker cannot stand in place of a credential.",
                "Use one line of text, 3 bytes or more, that does not end the way it or another marker begins, such as [REDACTED].",
                "\"a\\nb\" cannot stand in place of a credential; use one line of text, 3 bytes or more, that does not end the way it or another marker begins, such as [REDACTED]",
            ),
            (
                RuleError::Pattern {
                    name: "acme".to_owned(),
                    reason: "a group is not closed".to_owned(),
                },
                "The pattern of the shape acme cannot be read.",
                "Write the pattern in the syntax the documentation of a shape lists, and prove it with a text it matches.",
                "the pattern of the shape acme cannot be read: a group is not closed",
            ),
            (
                RuleError::Known,
                "The known values are too many or too long to be looked for at once.",
                "Hand over fewer values, and credentials alone.",
                "the known values are too many or too long to be looked for at once",
            ),
            (
                RuleError::Replacement,
                "A text that replaces a known value cannot stand in its place.",
                "Use one line of text, 3 bytes or more, that holds no known value and neither begins nor ends as it or another marker does, such as [GONE].",
                "a text that replaces a known value cannot stand in its place; use one line of text, 3 bytes or more, that holds no known value and neither begins nor ends as it or another marker does, such as [GONE]",
            ),
            (
                RuleError::MarkerKey,
                "The key markers are drawn with is too short.",
                "Give a key of 32 random bytes or more.",
                "the key markers are drawn with is shorter than 32 bytes",
            ),
        ] {
            let problem = error.explain(NO_RULES);
            assert_eq!(problem.code(), NO_RULES);
            assert_eq!(problem.what(), what);
            assert_eq!(
                problem.means(),
                "No redactor was made, so nothing is redacted until the rules are changed."
            );
            assert_eq!(problem.todo(), todo);
            assert_eq!(problem.detail(), Some(detail));
        }
    }

    #[test]
    fn a_value_that_is_too_large_says_what_stands_in_its_place() {
        let problem = TooMany.explain(NO_RULES);
        assert_eq!(problem.code(), NO_RULES);
        assert_eq!(
            problem.what(),
            "The value holds more values than a redactor reads."
        );
        assert_eq!(
            problem.means(),
            "Nothing of it was redacted, and the marker stands in its place."
        );
        assert_eq!(
            problem.todo(),
            "Redact a smaller value, or its text, which is read however long it is."
        );
        assert_eq!(
            problem.detail(),
            Some("the value holds more than 1000000 values, which is more than is read")
        );
    }

    #[test]
    fn a_leak_says_what_to_do_and_nothing_of_the_secret() {
        let problem = Leak.explain(NO_RULES);
        assert_eq!(problem.code(), NO_RULES);
        assert_eq!(problem.what(), "The text still holds a known secret.");
        assert_eq!(
            problem.means(),
            "It was not written, so the secret was not handed on."
        );
        assert_eq!(
            problem.todo(),
            "Find which rule should have removed it, or hand the redactor that secret in the way the text writes it."
        );
        assert_eq!(problem.detail(), None);
    }
}
