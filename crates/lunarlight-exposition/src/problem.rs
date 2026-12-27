//! A text of metrics that is not read, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::{Kind, MediaError};

/// What it is that failed, whatever is wrong.
const UNREADABLE: &str = "The metrics cannot be read.";

/// What it means: a scrape is taken whole or not at all.
const NOTHING: &str = "No metric was taken from the answer.";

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
            | Self::TextTooLong { .. } => {
                "Look for a label whose values never repeat, or raise the limit if there is none."
            }
            Self::NoEnd => "Ask again: the answer may have been cut short.",
            _ => "Mend the line in the program that writes it.",
        };
        Problem::of(code, [UNREADABLE, NOTHING, todo], self)
    }
}

impl Explain for MediaError {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self {
            Self::Unnamed => {
                "Have the program send the media type of its format, or say which it is."
            }
            Self::Protobuf | Self::Experimental => {
                "Ask for OpenMetrics 1.0 or the text format in the Accept header."
            }
            Self::Other => "Check that the address is the one the metrics are served at.",
        };
        Problem::of(code, [UNREADABLE, NOTHING, todo], self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Format, Limits};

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
}
