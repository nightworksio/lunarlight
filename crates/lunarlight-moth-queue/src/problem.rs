//! A queue's errors, explained.
//!
//! Each error's own sentence is its problem's detail, which is kept for
//! the log and left out of the document a client is answered with, as
//! every problem's detail is: a message's reason, or a queue's own words,
//! may quote what the application holds.

use lunarlight_problem::{Code, Explain, Problem};

use crate::message::{Unfit, Unreadable};
use crate::name::Misnamed;
use crate::queues::{Doubled, Unconsumed};
use crate::sender::{SenderError, SenderErrorKind};
use crate::table::NoVisibility;
use crate::tries::Failure;

/// What it means that a message was not sent.
const UNSENT: &str = "The message was not sent, and nothing it asks for is done.";

/// What it means that the application is not set up as it is to be: it
/// does not run as it was written until it is mended.
const UNSET: &str = "The application does not run as it was written.";

/// The problem of `code`, saying `what`, `means` and `todo`, its detail
/// the error's own sentence.
fn explained(
    code: Code,
    [what, means, todo]: [&'static str; 3],
    error: &impl std::fmt::Display,
) -> Problem {
    Problem::new(code, what, means, todo).with_detail(&error.to_string())
}

/// A value that is no message of its queue's: the message was written by
/// another version of the application, or by something else.
impl Explain for Unfit {
    fn explain(&self, code: Code) -> Problem {
        let said = [
            "A message is not one its queue takes.",
            "Its work is not done, and it is set aside after its tries.",
            "Send the message as the version of the application that reads it writes it.",
        ];
        explained(code, said, self)
    }
}

/// A delivery that could not be read as a message.
impl Explain for Unreadable {
    fn explain(&self, code: Code) -> Problem {
        let said = [
            "A delivery could not be read as a message.",
            "Its work is not done, and it is set aside, as no try would read it.",
            "Send each message through the application's queue, which writes it as it is read.",
        ];
        explained(code, said, self)
    }
}

/// A sending that failed, by whether sending again may help.
impl Explain for SenderError {
    fn explain(&self, code: Code) -> Problem {
        let said = match self.reason() {
            SenderErrorKind::Refused => [
                "The queue refused the message.",
                UNSENT,
                "Send a message the queue takes, as the detail says.",
            ],
            SenderErrorKind::Unavailable => [
                "The queue could not be reached.",
                UNSENT,
                "Try again later; a message sent again under its id is sent once.",
            ],
        };
        explained(code, said, self)
    }
}

/// A handler's work that failed, by whether trying again may do it.
impl Explain for Failure {
    fn explain(&self, code: Code) -> Problem {
        let means = if self.passes() {
            "The message is tried again after its wait, and set aside after its last try."
        } else {
            "The message is set aside at once, as trying again would only fail again."
        };
        let said = [
            "A message's work was not done.",
            means,
            "Read why in the detail, and mend what its handler needs.",
        ];
        explained(code, said, self)
    }
}

/// A queue given a second consumer.
impl Explain for Doubled {
    fn explain(&self, code: Code) -> Problem {
        let said = [
            "A queue was given a second consumer.",
            UNSET,
            "Add one consumer for each queue.",
        ];
        explained(code, said, self)
    }
}

/// A delivery from a queue that has no consumer here.
impl Explain for Unconsumed {
    fn explain(&self, code: Code) -> Problem {
        let said = [
            "A message came from a queue the application consumes none of.",
            "It is left for the version of the application that consumes it.",
            "Add a consumer for the queue, or send it nothing.",
        ];
        explained(code, said, self)
    }
}

/// A queue in a table whose messages would be claimed for no time.
impl Explain for NoVisibility {
    fn explain(&self, code: Code) -> Problem {
        let said = [
            "A queue would claim its messages for no time.",
            UNSET,
            "Claim each message for at least a millisecond.",
        ];
        explained(code, said, self)
    }
}

/// A queue's name or a message's id that is not one.
impl Explain for Misnamed {
    fn explain(&self, code: Code) -> Problem {
        let said = [
            "A queue's name or a message's id is not one.",
            UNSET,
            "Name each queue in lower-case letters, digits and `-`, and each id in ASCII.",
        ];
        explained(code, said, self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::mail;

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
        let failed = Failure::again("the service is down");
        let problems = [
            (unfit.explain(FAILED), unfit.to_string()),
            (unreadable.explain(FAILED), unreadable.to_string()),
            (refused.explain(FAILED), refused.to_string()),
            (doubled.explain(FAILED), doubled.to_string()),
            (unconsumed.explain(FAILED), unconsumed.to_string()),
            (NoVisibility.explain(FAILED), NoVisibility.to_string()),
            (misnamed.explain(FAILED), misnamed.to_string()),
            (failed.explain(FAILED), failed.to_string()),
        ];
        for (problem, detail) in problems {
            assert_eq!(problem.code(), FAILED);
            assert!(!problem.what().is_empty() && !problem.todo().is_empty());
            assert_eq!(problem.detail(), Some(detail.as_str()));
        }
    }

    #[test]
    fn a_failure_that_may_pass_is_told_from_one_that_never_will() {
        let again = Failure::again("down").explain(FAILED);
        let never = Failure::never("gone").explain(FAILED);
        assert!(again.means().contains("tried again"), "{}", again.means());
        assert!(
            never.means().contains("set aside at once"),
            "{}",
            never.means()
        );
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
