//! A workflow's errors, explained.
//!
//! Each error's own sentence is its problem's detail, which is kept for
//! the log and left out of the document a client is answered with, as
//! every problem's detail is: an instance's reason, or a store's own
//! words, may quote what the application holds.

use lunarlight_problem::{Code, Explain, Problem};

use crate::instances::{InstanceError, InstanceErrorKind};
use crate::name::Misnamed;
use crate::stop::{Stop, StopKind};
use crate::tries::Failure;
use crate::workflow::Doubled;

/// What it means that the application is not set up as it is to be: it
/// does not run as it was written until it is mended.
const UNSET: &str = "The application does not run as it was written.";

/// A workflow's name, an instance's id or a step's name that is not one.
impl Explain for Misnamed {
    fn explain(&self, code: Code) -> Problem {
        let said = [
            "A workflow's name, an instance's id or a step's name is not one.",
            UNSET,
            "Name each workflow in lower-case letters, digits and `-`, each instance in letters, digits, `_` and `-`, and each step without `/`.",
        ];
        Problem::of(code, said, self)
    }
}

/// A workflow added twice.
impl Explain for Doubled {
    fn explain(&self, code: Code) -> Problem {
        let said = [
            "A workflow was added twice.",
            UNSET,
            "Add each workflow once, under a name of its own.",
        ];
        Problem::of(code, said, self)
    }
}

/// An instance not started, or its status not read.
impl Explain for InstanceError {
    fn explain(&self, code: Code) -> Problem {
        let said = match self.reason() {
            InstanceErrorKind::Unfit => [
                "An instance's input cannot be written.",
                "The instance was not started.",
                "Start it with an input its type writes, as the detail says.",
            ],
            InstanceErrorKind::Unreached => [
                "The instances could not be reached.",
                "The instance was not started, or where it stands is not known.",
                "Try again later; an instance started again under its id runs once.",
            ],
        };
        Problem::of(code, said, self)
    }
}

/// A step's work that failed, by whether trying again may do it.
impl Explain for Failure {
    fn explain(&self, code: Code) -> Problem {
        let means = if self.passes() {
            "The step is tried again after its wait, and its instance fails after its last try."
        } else {
            "The step is not tried again, and its instance fails."
        };
        let said = [
            "A step's work was not done.",
            means,
            "Read why in the detail, and mend what the step needs.",
        ];
        Problem::of(code, said, self)
    }
}

/// A run that stopped, by whether its instance goes on.
impl Explain for Stop {
    fn explain(&self, code: Code) -> Problem {
        let said = match self.reason() {
            StopKind::Asleep => [
                "An instance sleeps.",
                "It goes on once the instant it sleeps until has come.",
                "Nothing; it is how a wait is kept.",
            ],
            StopKind::Lost => [
                "A runner lost an instance to another.",
                "The other goes on with it, and may do the step under way again.",
                "Key what a step must do once by its try's key; choose a lease longer than the longest step.",
            ],
            StopKind::Unreached => [
                "The steps of an instance could not be recorded or read.",
                "It goes on from its last step recorded, on a later run.",
                "Try again later, once the store answers.",
            ],
            _ => [
                "An instance failed.",
                "It is run no more, and keeps why.",
                "Read why in the detail, mend it, and start the instance anew.",
            ],
        };
        Problem::of(code, said, self)
    }
}

#[cfg(test)]
mod tests {
    use std::time::SystemTime;

    use super::*;
    use crate::{InstanceId, WorkflowName};

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        FAILED = "ACME-1" { status: 500, title: "Failed", docs: "See the detail." }
    }

    #[test]
    fn each_error_explains_itself_with_its_own_sentence_as_the_detail() {
        let misnamed = InstanceId::new("").unwrap_err();
        let doubled = Doubled(WorkflowName::new("orders").unwrap());
        let (unfit, unreached) = (
            InstanceError::unfit("deep"),
            InstanceError::unreached("down"),
        );
        let (again, never) = (Failure::again("down"), Failure::never("gone"));
        let stops = [
            Stop::asleep(SystemTime::UNIX_EPOCH),
            Stop::lost(),
            Stop::unreached("down"),
            Stop::failed("refused"),
        ];
        let mut problems = vec![
            (misnamed.explain(FAILED), misnamed.to_string()),
            (doubled.explain(FAILED), doubled.to_string()),
            (unfit.explain(FAILED), unfit.to_string()),
            (unreached.explain(FAILED), unreached.to_string()),
            (again.explain(FAILED), again.to_string()),
            (never.explain(FAILED), never.to_string()),
        ];
        problems.extend(
            stops
                .iter()
                .map(|stop| (stop.explain(FAILED), stop.to_string())),
        );
        for (problem, detail) in problems {
            assert_eq!(problem.code(), FAILED);
            assert!(!problem.what().is_empty() && !problem.todo().is_empty());
            assert_eq!(problem.detail(), Some(detail.as_str()));
        }
    }

    #[test]
    fn a_stop_that_ends_its_instance_is_told_from_one_that_goes_on() {
        let failed = Stop::failed("refused").explain(FAILED);
        let asleep = Stop::asleep(SystemTime::UNIX_EPOCH).explain(FAILED);
        assert_eq!(failed.what(), "An instance failed.");
        assert_eq!(asleep.what(), "An instance sleeps.");
        let never = Failure::never("gone").explain(FAILED);
        assert_eq!(
            never.means(),
            "The step is not tried again, and its instance fails."
        );
        let unfit = InstanceError::unfit("deep").explain(FAILED);
        assert_eq!(unfit.what(), "An instance's input cannot be written.");
    }
}
