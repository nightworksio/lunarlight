//! A duration that was not read, and a page that was not read to its end,
//! explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::{DurationError, StopKind, messages};

impl Explain for DurationError {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self {
            Self::Syntax => messages::explained_duration_syntax(),
            Self::Calendar => messages::explained_duration_calendar(),
            Self::TooLong => messages::explained_duration_too_long(),
        };
        Problem::saying(
            code,
            &messages::explained_duration_what(),
            &messages::explained_duration_means(),
            &todo,
        )
        .detailed(self)
    }
}

/// A page stopped for this reason, explained without the place: a
/// [`Stop`](crate::Stop) is explained so, with the line it names as the
/// detail.
impl Explain for StopKind {
    fn explain(&self, code: Code) -> Problem {
        let (means, todo) = match self {
            Self::TooLarge { .. } => (
                messages::explained_stop_unread(),
                messages::explained_stop_too_large(),
            ),
            Self::TooDeep { .. } => (
                messages::explained_stop_cut(),
                messages::explained_stop_too_deep(),
            ),
            Self::Syntax => (
                messages::explained_stop_cut(),
                messages::explained_stop_syntax(),
            ),
        };
        Problem::saying(code, &messages::explained_stop_what(), &means, &todo).detailed(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Stop;

    const UNTAKEN: &str = "No length of time was taken from it.";
    const CUT: &str = "The data the page holds before that point was read, and none after it.";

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
