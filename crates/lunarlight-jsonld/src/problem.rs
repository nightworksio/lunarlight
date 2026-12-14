//! A duration that was not read, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::DurationError;

/// What it means that a duration was not read: no length was taken from
/// it.
const UNTAKEN: &str = "No length of time was taken from it.";

impl Explain for DurationError {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self {
            Self::Syntax => "Write it as ISO 8601 writes a duration, such as PT1H30M or P1DT2H.",
            Self::Calendar => {
                "Give it in weeks, days, hours, minutes and seconds, which each have one length."
            }
            Self::TooLong => "Give a duration shorter than 292 billion years.",
        };
        Problem::new(code, "The duration is not valid.", UNTAKEN, todo)
            .with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        NO_TIME = "ACME-1" { status: 422, title: "No time", docs: "Send another duration." }
    }

    #[test]
    fn each_refusal_says_what_it_means_and_what_to_do() {
        let cases = [
            (DurationError::Syntax, "Write it as ISO 8601"),
            (DurationError::Calendar, "Give it in weeks"),
            (DurationError::TooLong, "Give a duration shorter"),
        ];
        for (error, todo) in cases {
            let problem = error.explain(NO_TIME);
            assert_eq!(problem.code(), NO_TIME);
            assert_eq!(problem.what(), "The duration is not valid.");
            assert_eq!(problem.means(), UNTAKEN);
            assert!(problem.todo().starts_with(todo), "{error}");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
    }
}
