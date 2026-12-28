//! Three texts that cannot be merged, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::{Error, Kind, messages};

impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let (means, todo) = match self.reason() {
            Kind::TooManyLines { .. } => (
                messages::explained_longer_means(),
                messages::explained_longer_todo(),
            ),
            Kind::TooManyEdits { .. } => (
                messages::explained_apart_means(),
                messages::explained_apart_todo(),
            ),
        };
        Problem::saying(code, &messages::explained_what(), &means, &todo).detailed(self)
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_said::Says as _;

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
            assert!(problem.said().is_some(), "{error}");
            assert_eq!(
                problem.detail_said().map(lunarlight_said::Said::json),
                Some(error.said().json())
            );
        }
    }
}
