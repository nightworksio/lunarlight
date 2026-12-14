//! A duration that was not read, and a page that was not read to its end,
//! explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::{DurationError, StopKind};

/// What it means that a duration was not read: no length was taken from
/// it.
const UNTAKEN: &str = "No length of time was taken from it.";

/// What it means that a page stopped short of its end: what came before
/// the stop was read.
const CUT: &str = "The data the page holds before that point was read, and none after it.";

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

/// A page stopped for this reason, explained without the place: a
/// [`Stop`](crate::Stop) is explained so, with the line it names as the
/// detail.
impl Explain for StopKind {
    fn explain(&self, code: Code) -> Problem {
        let (means, todo) = match self {
            Self::TooLarge { .. } => (
                "None of the page was read.",
                "Check that the address is the page you meant, or raise the limit of its bytes if it is.",
            ),
            Self::TooDeep { .. } => (
                CUT,
                "Check that the address is the page you meant, or raise the limit of its depth if it is.",
            ),
            Self::Syntax => (CUT, "Fetch the page again, whole: it ends inside a tag."),
        };
        Problem::new(code, "The page was not read to its end.", means, todo)
            .with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Stop;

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

    #[test]
    fn each_stop_says_what_it_means_and_what_to_do() {
        let cases = [
            (
                StopKind::TooLarge { limit: 1 },
                "None of the page",
                "raise the limit of its bytes",
            ),
            (
                StopKind::TooDeep { limit: 1 },
                CUT,
                "raise the limit of its depth",
            ),
            (StopKind::Syntax, CUT, "Fetch the page again"),
        ];
        for (kind, means, todo) in cases {
            let problem = kind.explain(NO_TIME);
            assert_eq!(problem.what(), "The page was not read to its end.");
            assert!(problem.means().starts_with(means), "{kind}");
            assert!(problem.todo().contains(todo), "{kind}");
            assert_eq!(problem.detail(), Some(kind.to_string().as_str()));
        }
        let stop = Stop::new(StopKind::Syntax, "<p>\n<a", 4);
        let problem = stop.explain(NO_TIME);
        assert_eq!(problem.detail(), Some("line 2: the page ends inside a tag"));
    }
}
