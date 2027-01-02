//! A queue's errors, explained.
//!
//! Each error's own sentence is its problem's detail, which is kept for
//! the log and left out of the document a client is answered with, as
//! every problem's detail is: a message's reason, or a queue's own words,
//! may quote what the application holds.

use lunarlight_problem::{Code, Explain, Problem};

use crate::kept::KeptQueueError;
use crate::message::{Unfit, Unreadable};
use crate::messages;
use crate::name::QueueNameError;
use crate::queues::{Doubled, Unconsumed};
use crate::sender::{SenderError, SenderErrorKind};
use crate::table::NoVisibility;

/// A value that is no message of its queue's: the message was written by
/// another version of the application, or by something else.
impl Explain for Unfit {
    fn explain(&self, code: Code) -> Problem {
        Problem::saying(
            code,
            &messages::explained_unfit_what(),
            &messages::explained_unfit_means(),
            &messages::explained_unfit_todo(),
        )
        .detailed(self)
    }
}

/// A delivery that could not be read as a message.
impl Explain for Unreadable {
    fn explain(&self, code: Code) -> Problem {
        Problem::saying(
            code,
            &messages::explained_unreadable_what(),
            &messages::explained_unreadable_means(),
            &messages::explained_unreadable_todo(),
        )
        .detailed(self)
    }
}

/// A sending that failed, by whether sending again may help.
impl Explain for SenderError {
    fn explain(&self, code: Code) -> Problem {
        let (what, todo) = match self.reason() {
            SenderErrorKind::Refused => (
                messages::explained_refused_what(),
                messages::explained_refused_todo(),
            ),
            SenderErrorKind::Unavailable => (
                messages::explained_unavailable_what(),
                messages::explained_unavailable_todo(),
            ),
        };
        Problem::saying(code, &what, &messages::explained_unsent(), &todo).detailed(self)
    }
}

/// A queue given a second consumer.
impl Explain for Doubled {
    fn explain(&self, code: Code) -> Problem {
        Problem::saying(
            code,
            &messages::explained_doubled_what(),
            &messages::explained_unset(),
            &messages::explained_doubled_todo(),
        )
        .detailed(self)
    }
}

/// A delivery from a queue that has no consumer here.
impl Explain for Unconsumed {
    fn explain(&self, code: Code) -> Problem {
        Problem::saying(
            code,
            &messages::explained_unconsumed_what(),
            &messages::explained_unconsumed_means(),
            &messages::explained_unconsumed_todo(),
        )
        .detailed(self)
    }
}

/// A queue in a table whose messages would be claimed for no time.
impl Explain for NoVisibility {
    fn explain(&self, code: Code) -> Problem {
        Problem::saying(
            code,
            &messages::explained_no_visibility_what(),
            &messages::explained_unset(),
            &messages::explained_no_visibility_todo(),
        )
        .detailed(self)
    }
}

/// A queue that cannot be kept in a key-value store as it was asked for.
impl Explain for KeptQueueError {
    fn explain(&self, code: Code) -> Problem {
        match self {
            Self::NoVisibility => NoVisibility.explain(code),
            Self::Unproven => Problem::saying(
                code,
                &messages::explained_unproven_what(),
                &messages::explained_unset(),
                &messages::explained_unproven_todo(),
            )
            .detailed(self),
        }
    }
}

/// A queue's name or a message's id that is not one.
impl Explain for QueueNameError {
    fn explain(&self, code: Code) -> Problem {
        Problem::saying(
            code,
            &messages::explained_misnamed_what(),
            &messages::explained_unset(),
            &messages::explained_misnamed_todo(),
        )
        .detailed(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::mail;

    const UNSENT: &str = "The message was not sent, and nothing it asks for is done.";

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        FAILED = "ACME-1" { status: 500, title: "Failed", docs: "See the detail." }
    }

    #[test]
    fn each_error_explains_itself_with_its_own_sentence_as_the_detail() {
        let misnamed = crate::QueueName::new("Mail").unwrap_err();
        let (unfit, unreadable) = (Unfit::new("it has no url"), Unreadable::new("no id"));
        let refused = SenderError::refused("too large");
        let (doubled, unconsumed) = (Doubled(mail()), Unconsumed::of(&mail()));
        let problems = [
            (unfit.explain(FAILED), unfit.to_string()),
            (unreadable.explain(FAILED), unreadable.to_string()),
            (refused.explain(FAILED), refused.to_string()),
            (doubled.explain(FAILED), doubled.to_string()),
            (unconsumed.explain(FAILED), unconsumed.to_string()),
            (NoVisibility.explain(FAILED), NoVisibility.to_string()),
            (
                KeptQueueError::NoVisibility.explain(FAILED),
                NoVisibility.to_string(),
            ),
            (
                KeptQueueError::Unproven.explain(FAILED),
                KeptQueueError::Unproven.to_string(),
            ),
            (misnamed.explain(FAILED), misnamed.to_string()),
        ];
        for (problem, detail) in problems {
            assert_eq!(problem.code(), FAILED);
            assert!(!problem.what().is_empty() && !problem.todo().is_empty());
            assert_eq!(problem.detail(), Some(detail.as_str()));
        }
    }

    #[test]
    fn a_queue_that_refused_is_told_from_one_that_did_not_answer() {
        let refused = SenderError::refused("too large").explain(FAILED);
        let away = SenderError::unavailable("no answer").explain(FAILED);
        assert_eq!(refused.what(), "The queue refused the message.");
        assert_eq!(away.what(), "The queue could not be reached.");
        assert_eq!(refused.means(), UNSENT);
    }
}
