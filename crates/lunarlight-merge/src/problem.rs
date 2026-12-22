//! Three texts that cannot be merged, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::{Error, Kind};

/// What happened, whichever bound the texts passed.
const WHAT: &str = "The texts cannot be merged.";

/// What it means that a text has more lines than are merged, and what to
/// do: a text that long is often not the one meant.
const LONGER: (&str, &str) = (
    "One of the texts has more lines than this application merges.",
    "Check that it is the text you meant, or raise the limit.",
);

/// What it means that a side differs from the base by more lines than are
/// merged, and what to do: texts that far apart are often not versions of
/// one text.
const APART: (&str, &str) = (
    "One side differs from the base by more lines than this application merges.",
    "Check that the three texts are versions of one text, or raise the limit.",
);

impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let (means, todo) = match self.reason() {
            Kind::TooManyLines { .. } => LONGER,
            Kind::TooManyEdits { .. } => APART,
        };
        Problem::new(code, WHAT, means, todo).with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Version;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        NO_MERGE = "ACME-1" { status: 422, title: "No merge", docs: "Send other texts." }
    }

    #[test]
    fn each_refusal_says_what_it_means_and_what_to_do() {
        let cases = [
            (
                Error::new(Kind::TooManyLines { most: 3 }, Version::Ours),
                "One of the texts has more lines than this application merges.",
                "Check that it is the text you meant, or raise the limit.",
            ),
            (
                Error::new(Kind::TooManyEdits { most: 7 }, Version::Theirs),
                "One side differs from the base by more lines than this application merges.",
                "Check that the three texts are versions of one text, or raise the limit.",
            ),
        ];
        for (error, means, todo) in cases {
            let problem = error.explain(NO_MERGE);
            assert_eq!(problem.code(), NO_MERGE);
            assert_eq!(problem.what(), "The texts cannot be merged.");
            assert_eq!(problem.means(), means);
            assert_eq!(problem.todo(), todo);
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
    }
}
