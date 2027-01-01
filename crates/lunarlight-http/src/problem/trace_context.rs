//! A `traceparent` and a `tracestate` that could not be read, explained.
//!
//! Each error's own sentence is its problem's detail, which is kept for the
//! log and left out of the document a client is answered with, as every
//! problem's detail is.

use lunarlight_problem::{Code, Explain, Problem};

use crate::messages;
use crate::trace_context::{TraceStateError, TraceparentError};

/// A `traceparent` that could not be read.
impl Explain for TraceparentError {
    fn explain(&self, code: Code) -> Problem {
        Problem::saying(
            code,
            &messages::explained_traceparent_what(),
            &messages::explained_traceparent_means(),
            &messages::explained_traceparent_todo(),
        )
        .detailed(self)
    }
}

/// A `tracestate` that could not be read.
impl Explain for TraceStateError {
    fn explain(&self, code: Code) -> Problem {
        Problem::saying(
            code,
            &messages::explained_tracestate_what(),
            &messages::explained_tracestate_means(),
            &messages::explained_tracestate_todo(),
        )
        .detailed(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What it means that a trace context was not read: the request is traced
    /// all the same, as the first span of a trace of its own.
    const UNREAD: &str = "The request is traced as the first span of a trace of its own.";

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        FAILED = "ACME-1" { status: 500, title: "Failed", docs: "See the detail." }
    }

    #[test]
    fn each_error_explains_itself_with_its_own_sentence_as_the_detail() {
        let problems = [
            (
                TraceparentError::Malformed.explain(FAILED),
                TraceparentError::Malformed.to_string(),
                [
                    "A traceparent could not be read.",
                    UNREAD,
                    "Send a traceparent as W3C Trace Context writes one.",
                ],
            ),
            (
                TraceStateError::Key.explain(FAILED),
                TraceStateError::Key.to_string(),
                [
                    "A tracestate could not be read.",
                    "The trace is carried on without what the services before kept of their own.",
                    "Send a tracestate as W3C Trace Context writes one.",
                ],
            ),
        ];
        for (problem, detail, [what, means, todo]) in problems {
            assert_eq!(problem.code(), FAILED);
            assert_eq!(
                [problem.what(), problem.means(), problem.todo()],
                [what, means, todo]
            );
            assert_eq!(problem.detail(), Some(detail.as_str()));
        }
        assert_eq!(
            TraceparentError::ZeroTraceId.explain(FAILED).means(),
            UNREAD
        );
    }
}
