//! A queue's errors, explained.
//!
//! Each error's own sentence is its problem's detail, which is kept for
//! the log and left out of the document a client is answered with, as
//! every problem's detail is: a message's reason, or a queue's own words,
//! may quote what the application holds.

use lunarlight_problem::{Code, Explain, Problem};

use crate::kept::Unkept;
use crate::message::{Unfit, Unreadable};
use crate::name::Misnamed;
use crate::queues::{Doubled, Unconsumed};
use crate::sender::{SenderError, SenderErrorKind};
use crate::table::NoVisibility;

/// What it means that a message was not sent.
const UNSENT: &str = "The message was not sent, and nothing it asks for is done.";

/// What it means that the application is not set up as it is to be: it
/// does not run as it was written until it is mended.
const UNSET: &str = "The application does not run as it was written.";

/// A value that is no message of its queue's: the message was written by
/// another version of the application, or by something else.
impl Explain for Unfit {
    fn explain(&self, code: Code) -> Problem {
        let said = [
            "A message is not one its queue takes.",
            "Its work is not done, and it is set aside after its tries.",
            "Send the message as the version of the application that reads it writes it.",
        ];
        Problem::of(code, said, self)
    }
}

/// A delivery that could not be read as a message.
impl Explain for Unreadable {
    fn explain(&self, code: Code) -> Problem {
        let said = [
            "A delivery is no event its queue could read a message of.",
            "Its work is not done, and it is set aside, as no try would read it.",
            "Send each message as an event of CloudEvents 1.0 whose data is the message as JSON.",
        ];
        Problem::of(code, said, self)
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
        Problem::of(code, said, self)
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
        Problem::of(code, said, self)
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
        Problem::of(code, said, self)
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
        Problem::of(code, said, self)
    }
}

/// A queue that cannot be kept in a key-value store as it was asked for.
impl Explain for Unkept {
    fn explain(&self, code: Code) -> Problem {
        let said = match self {
            Self::NoVisibility => return NoVisibility.explain(code),
            Self::Unproven => [
                "A queue's store does not promise that a message is one consumer's.",
                UNSET,
                "Keep the queue in another store, or make it with `KvQueue::shared` where a message's work may be done twice at once.",
            ],
        };
        Problem::of(code, said, self)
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
        Problem::of(code, said, self)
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
        let problems = [
            (unfit.explain(FAILED), unfit.to_string()),
            (unreadable.explain(FAILED), unreadable.to_string()),
            (refused.explain(FAILED), refused.to_string()),
            (doubled.explain(FAILED), doubled.to_string()),
            (unconsumed.explain(FAILED), unconsumed.to_string()),
            (NoVisibility.explain(FAILED), NoVisibility.to_string()),
            (
                Unkept::NoVisibility.explain(FAILED),
                NoVisibility.to_string(),
            ),
            (
                Unkept::Unproven.explain(FAILED),
                Unkept::Unproven.to_string(),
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
