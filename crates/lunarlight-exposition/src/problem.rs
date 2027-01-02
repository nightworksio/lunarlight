//! A text of metrics that is not read, and families that are not written,
//! explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::{Kind, MediaError, WriteError, WriteKind, messages};

/// A text refused for this reason, explained without the place: an
/// [`Error`](crate::Error) is explained so, with the line it names as the
/// detail.
impl Explain for Kind {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self {
            Self::TooLarge { .. }
            | Self::TooManyFamilies { .. }
            | Self::TooManySamples { .. }
            | Self::TooManyLabels { .. }
            | Self::TextTooLong { .. } => messages::explained_todo_larger(),
            Self::NoEnd => messages::explained_todo_no_end(),
            _ => messages::explained_todo_other(),
        };
        Problem::saying(
            code,
            &messages::explained_what(),
            &messages::explained_means(),
            &todo,
        )
        .detailed(self)
    }
}

impl Explain for MediaError {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self {
            Self::Unnamed => messages::explained_todo_unnamed(),
            Self::Protobuf | Self::Experimental => messages::explained_todo_unread(),
            Self::Other => messages::explained_todo_elsewhere(),
        };
        Problem::saying(
            code,
            &messages::explained_what(),
            &messages::explained_means(),
            &todo,
        )
        .detailed(self)
    }
}

/// A family not written for this reason, explained without its place: a
/// [`WriteError`] is explained so, with the family it names as the detail.
impl Explain for WriteKind {
    fn explain(&self, code: Code) -> Problem {
        Problem::saying(
            code,
            &messages::explained_unwritten_what(),
            &messages::explained_unwritten_means(),
            &messages::explained_unwritten_todo(),
        )
        .detailed(self)
    }
}

impl Explain for WriteError {
    fn explain(&self, code: Code) -> Problem {
        self.reason().explain(code).detailed(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Format, Limits};

    const UNREADABLE: &str = "The metrics cannot be read.";
    const NOTHING: &str = "No metric was taken from the answer.";

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        NO_METRICS = "ACME-1" { status: 502, title: "No metrics", docs: "Ask again." }
    }

    #[test]
    fn each_refusal_says_what_to_do() {
        for (error, todo) in [
            (
                MediaError::Unnamed,
                "Have the program send the media type of its format, or say which it is.",
            ),
            (
                MediaError::Protobuf,
                "Ask for OpenMetrics 1.0 or the text format in the Accept header.",
            ),
            (
                MediaError::Experimental,
                "Ask for OpenMetrics 1.0 or the text format in the Accept header.",
            ),
            (
                MediaError::Other,
                "Check that the address is the one the metrics are served at.",
            ),
        ] {
            let problem = error.explain(NO_METRICS);
            assert_eq!(problem.code(), NO_METRICS);
            assert_eq!([problem.what(), problem.means()], [UNREADABLE, NOTHING]);
            assert_eq!(problem.todo(), todo);
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
    }

    #[test]
    fn a_text_refused_names_its_line_and_what_to_do() {
        let read = |text: &str, limits| {
            crate::read(text.as_bytes(), Format::OpenMetrics, limits)
                .unwrap_err()
                .explain(NO_METRICS)
        };
        let limits = Limits::new();
        for (problem, detail, todo) in [
            (
                read("a 1\na 2\n", limits.samples(1)),
                "line 2: the text has more samples than the 1 that are read",
                "Look for a label whose values never repeat, or raise the limit if there is none.",
            ),
            (
                read("a 1\n", limits),
                "line 2: the text does not end with # EOF",
                "Ask again: the answer may have been cut short.",
            ),
            (
                read("a one\n", limits),
                "line 1: the value is not a number",
                "Mend the line in the program that writes it.",
            ),
        ] {
            assert_eq!([problem.what(), problem.means()], [UNREADABLE, NOTHING]);
            assert_eq!(problem.detail(), Some(detail));
            assert_eq!(problem.todo(), todo);
        }
    }

    #[test]
    fn a_family_not_written_names_its_place_and_what_to_do() {
        let families = [crate::Family::new("", crate::MetricType::Gauge)];
        let refused = crate::Writing::text().write(&families).unwrap_err();
        for (problem, detail) in [
            (
                refused.explain(NO_METRICS),
                "family 0: the family has no name",
            ),
            (
                refused.reason().explain(NO_METRICS),
                "the family has no name",
            ),
        ] {
            assert_eq!(problem.code(), NO_METRICS);
            assert_eq!(
                [problem.what(), problem.means(), problem.todo()],
                [
                    "The metrics cannot be written.",
                    "No metric was served.",
                    "Mend the family in the program that makes it.",
                ]
            );
            assert_eq!(problem.detail(), Some(detail));
        }
    }
}
