//! Why the runtime API could not be read, and why a runtime stops,
//! explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::{RunError, RuntimeError, messages};

/// Where the runtime API is is Lambda's to say, so a variable that is not
/// set means the program runs elsewhere; a deadline that is no moment is
/// Lambda's own fault; and an event longer than is read is the caller's to
/// make smaller, or the runtime's limit to raise.
impl Explain for RuntimeError {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = match self {
            Self::Unset => (
                messages::explained_unset_what(),
                messages::explained_unstarted(),
                messages::explained_unset_todo(),
            ),
            Self::NotAnAddress => (
                messages::explained_address_what(),
                messages::explained_unstarted(),
                messages::explained_address_todo(),
            ),
            Self::Deadline => (
                messages::explained_deadline_what(),
                messages::explained_unanswered(),
                messages::explained_deadline_todo(),
            ),
            Self::TooLarge(_) => (
                messages::explained_too_large_what(),
                messages::explained_unanswered(),
                messages::explained_too_large_todo(),
            ),
        };
        let problem = Problem::saying(code, &what, &means, &todo);
        match self {
            Self::TooLarge(_) => problem.detailed(self),
            Self::Unset | Self::NotAnAddress | Self::Deadline => problem,
        }
    }
}

/// A runtime API that cannot be reached is explained as any request that
/// was not answered is. One that refuses, or hands over an invocation it
/// does not name, is Lambda's, and the process ends for a new one.
impl Explain for RunError {
    fn explain(&self, code: Code) -> Problem {
        let (what, todo) = match self {
            Self::Unreachable(error) => return error.explain(code),
            Self::Refused(_) => (
                messages::explained_refused_what(),
                messages::explained_refused_todo(),
            ),
            Self::Unidentified => (
                messages::explained_unidentified_what(),
                messages::explained_unidentified_todo(),
            ),
        };
        let problem = Problem::saying(code, &what, &messages::explained_stopped(), &todo);
        match self {
            Self::Refused(_) => problem.detailed(self),
            Self::Unreachable(_) | Self::Unidentified => problem,
        }
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_http::{HttpError, TooLong, UnansweredKind};
    use lunarlight_secret::SecretText;

    use super::*;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        LAMBDA = "ACME-4" { status: 500, title: "Lambda not served", docs: "Run under Lambda." }
    }

    #[test]
    fn each_reason_the_runtime_api_was_not_read_says_whose_it_is() {
        for (error, (what, means, todo)) in [
            (
                RuntimeError::Unset,
                (
                    "AWS_LAMBDA_RUNTIME_API is not set, so this is not running as a Lambda function's runtime.",
                    "The runtime did not start, and took no invocation.",
                    "Run the program as a Lambda function's runtime, where Lambda sets AWS_LAMBDA_RUNTIME_API.",
                ),
            ),
            (
                RuntimeError::NotAnAddress,
                (
                    "AWS_LAMBDA_RUNTIME_API names no host and port.",
                    "The runtime did not start, and took no invocation.",
                    "Run the program where Lambda sets AWS_LAMBDA_RUNTIME_API, which names a host and a port.",
                ),
            ),
            (
                RuntimeError::Deadline,
                (
                    "The invocation's deadline is not a moment in milliseconds.",
                    "The invocation was not answered.",
                    "Report it to AWS: the runtime API wrote a deadline as it does not document one.",
                ),
            ),
        ] {
            let problem = error.explain(LAMBDA);
            assert_eq!(problem.code(), LAMBDA);
            assert_eq!(
                (problem.what(), problem.means(), problem.todo()),
                (what, means, todo)
            );
            assert_eq!(problem.detail(), None, "{error:?} says it all");
        }
    }

    #[test]
    fn an_event_too_long_names_the_limit_that_held_in_its_detail() {
        let error = RuntimeError::TooLarge(TooLong::new(4096));
        let problem = error.explain(LAMBDA);
        assert_eq!(
            problem.what(),
            "The invocation's event is longer than the runtime reads."
        );
        assert_eq!(problem.means(), "The invocation was not answered.");
        assert_eq!(
            problem.todo(),
            "Invoke the function with a smaller event, or raise the most of an event the runtime reads."
        );
        assert_eq!(problem.detail(), Some(error.to_string().as_str()));
    }

    #[test]
    fn a_runtime_that_stops_says_why_and_that_lambda_starts_another() {
        let url = SecretText::plain("http://127.0.0.1:9001/2018-06-01/runtime/invocation/next");
        let error = HttpError::new(UnansweredKind::Unconnected, &url, "nothing listens");
        assert_eq!(
            RunError::Unreachable(error.clone()).explain(LAMBDA),
            error.explain(LAMBDA),
            "an unreachable runtime API is a request nothing answered"
        );
        let refused = RunError::Refused(500).explain(LAMBDA);
        assert_eq!(refused.code(), LAMBDA);
        assert_eq!(refused.what(), "Lambda's runtime API refused the runtime.");
        assert_eq!(refused.detail(), Some("the runtime API answered 500"));
        assert_eq!(
            refused.means(),
            "The runtime takes no more invocations, and Lambda starts a new process for the next one."
        );
        assert_eq!(
            refused.todo(),
            "Let the process end, as Lambda asks; if it recurs, read the function's logs."
        );
        let unidentified = RunError::Unidentified.explain(LAMBDA);
        assert_eq!(
            unidentified.what(),
            "Lambda's runtime API handed over an invocation without an id."
        );
        assert_eq!(
            unidentified.means(),
            "The runtime takes no more invocations, and Lambda starts a new process for the next one."
        );
        assert_eq!(
            unidentified.todo(),
            "Let the process end, as Lambda asks; if it recurs, report it to AWS."
        );
    }
}
