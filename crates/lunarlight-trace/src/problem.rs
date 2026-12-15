//! Tracing's errors, explained.
//!
//! Each error's own sentence is its problem's detail, which is kept for the
//! log and left out of the document a client is answered with, as every
//! problem's detail is.

use lunarlight_problem::{Code, Explain, Problem};

use crate::context::{TraceStateError, TraceparentError};
use crate::export::ExportError;

/// What it means that a trace context was not read: the request is traced
/// all the same, as the first span of a trace of its own.
const UNREAD: &str = "The request is traced as the first span of a trace of its own.";

/// Records a collector did not take, by whether sending again may help.
impl Explain for ExportError {
    fn explain(&self, code: Code) -> Problem {
        let means = "What was sent is counted as failed, and is not sent again.";
        let said = if self.may_pass() {
            [
                "The collector could not take what was sent now.",
                means,
                "Wait, and send what is held again.",
            ]
        } else {
            [
                "The collector did not take what was sent.",
                means,
                "Send to the collector's address for the signal, with the headers it asks for.",
            ]
        };
        Problem::of(code, said, self)
    }
}

/// A `traceparent` that could not be read.
impl Explain for TraceparentError {
    fn explain(&self, code: Code) -> Problem {
        let said = [
            "A traceparent could not be read.",
            UNREAD,
            "Send a traceparent as W3C Trace Context writes one.",
        ];
        Problem::of(code, said, self)
    }
}

/// A `tracestate` that could not be read.
impl Explain for TraceStateError {
    fn explain(&self, code: Code) -> Problem {
        let said = [
            "A tracestate could not be read.",
            "The trace is carried on without what the services before kept of their own.",
            "Send a tracestate as W3C Trace Context writes one.",
        ];
        Problem::of(code, said, self)
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_http::UnansweredKind;

    use super::*;
    use crate::export::Signal;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        FAILED = "ACME-1" { status: 500, title: "Failed", docs: "See the detail." }
    }

    #[test]
    fn each_error_explains_itself_with_its_own_sentence_as_the_detail() {
        let busy = ExportError::Refused {
            signal: Signal::Traces,
            status: 503,
            records: 2,
        };
        let refused = ExportError::Refused {
            signal: Signal::Metrics,
            status: 401,
            records: 2,
        };
        let problems = [
            (busy.explain(FAILED), busy.to_string()),
            (refused.explain(FAILED), refused.to_string()),
            (
                TraceparentError::Malformed.explain(FAILED),
                TraceparentError::Malformed.to_string(),
            ),
            (
                TraceStateError::Key.explain(FAILED),
                TraceStateError::Key.to_string(),
            ),
        ];
        for (problem, detail) in problems {
            assert_eq!(problem.code(), FAILED);
            assert!(!problem.what().is_empty() && !problem.todo().is_empty());
            assert_eq!(problem.detail(), Some(detail.as_str()));
        }
    }

    #[test]
    fn a_collector_that_may_take_them_later_is_told_from_one_that_will_not() {
        let away = ExportError::Unanswered {
            signal: Signal::Logs,
            unanswered: UnansweredKind::TimedOut,
            records: 1,
        };
        let refused = ExportError::Refused {
            signal: Signal::Logs,
            status: 400,
            records: 1,
        };
        assert_eq!(
            away.explain(FAILED).what(),
            "The collector could not take what was sent now."
        );
        assert_eq!(
            refused.explain(FAILED).what(),
            "The collector did not take what was sent."
        );
        assert_eq!(
            TraceparentError::ZeroTraceId.explain(FAILED).means(),
            UNREAD
        );
    }
}
