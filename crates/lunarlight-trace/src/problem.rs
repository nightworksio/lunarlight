//! Tracing's errors, explained.
//!
//! Each error's own sentence is its problem's detail, which is kept for the
//! log and left out of the document a client is answered with, as every
//! problem's detail is.

use lunarlight_problem::{Code, Explain, Problem};

use crate::context::{TraceStateError, TraceparentError};
use crate::export::ExportError;
use crate::messages;

/// Records a collector did not take, by whether sending again may help.
impl Explain for ExportError {
    fn explain(&self, code: Code) -> Problem {
        let means = messages::explained_export_means();
        let (what, todo) = if self.may_pass() {
            (
                messages::explained_export_later_what(),
                messages::explained_export_later_todo(),
            )
        } else {
            (
                messages::explained_export_refused_what(),
                messages::explained_export_refused_todo(),
            )
        };
        Problem::saying(code, &what, &means, &todo).detailed(self)
    }
}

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
    use lunarlight_http::UnansweredKind;
    use lunarlight_said::{Message, Said, Says as _};

    use super::*;
    use crate::export::Signal;

    /// What it means that a trace context was not read: the request is traced
    /// all the same, as the first span of a trace of its own.
    const UNREAD: &str = "The request is traced as the first span of a trace of its own.";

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
            (busy.explain(FAILED), Message::of(&busy)),
            (refused.explain(FAILED), Message::of(&refused)),
            (
                TraceparentError::Malformed.explain(FAILED),
                Message::of(&TraceparentError::Malformed),
            ),
            (
                TraceStateError::Key.explain(FAILED),
                Message::of(&TraceStateError::Key),
            ),
        ];
        for (problem, detail) in problems {
            assert_eq!(problem.code(), FAILED);
            assert!(!problem.what().is_empty() && !problem.todo().is_empty());
            assert_eq!(problem.detail(), Some(detail.english()));
            assert!(problem.said().is_some(), "{detail}");
            assert_eq!(
                problem.detail_said().map(Said::json),
                Some(detail.said().json())
            );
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
