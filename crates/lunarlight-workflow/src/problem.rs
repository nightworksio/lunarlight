//! A workflow's errors, explained.
//!
//! Each error's own sentence is its problem's detail, which is kept for
//! the log and left out of the document a client is answered with, as
//! every problem's detail is: an instance's reason, or a store's own
//! words, may quote what the application holds.

use lunarlight_problem::{Code, Explain, Problem};

use crate::instances::{InstanceError, InstanceErrorKind};
use crate::messages;
use crate::name::WorkflowNameError;
use crate::stop::{StopError, StopKind};
use crate::workflow::DoubledWorkflow;

/// A workflow's name, an instance's id or a step's name that is not one.
impl Explain for WorkflowNameError {
    fn explain(&self, code: Code) -> Problem {
        Problem::saying(
            code,
            &messages::explained_bad_name_what(),
            &messages::explained_unset(),
            &messages::explained_bad_name_todo(),
        )
        .detailed(self)
    }
}

/// A workflow added twice.
impl Explain for DoubledWorkflow {
    fn explain(&self, code: Code) -> Problem {
        Problem::saying(
            code,
            &messages::explained_added_twice_what(),
            &messages::explained_unset(),
            &messages::explained_added_twice_todo(),
        )
        .detailed(self)
    }
}

/// An instance not started, or its status not read.
impl Explain for InstanceError {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = match self.reason() {
            InstanceErrorKind::Unfit => (
                messages::explained_unfit_what(),
                messages::explained_unfit_means(),
                messages::explained_unfit_todo(),
            ),
            InstanceErrorKind::Unreached => (
                messages::explained_unreached_what(),
                messages::explained_unreached_means(),
                messages::explained_unreached_todo(),
            ),
        };
        Problem::saying(code, &what, &means, &todo).detailed(self)
    }
}

/// A run that stopped, by whether its instance goes on.
impl Explain for StopError {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = match self.reason() {
            StopKind::Asleep => (
                messages::explained_stopped_asleep_what(),
                messages::explained_stopped_asleep_means(),
                messages::explained_stopped_asleep_todo(),
            ),
            StopKind::Lost => (
                messages::explained_stopped_lost_what(),
                messages::explained_stopped_lost_means(),
                messages::explained_stopped_lost_todo(),
            ),
            StopKind::Unreached => (
                messages::explained_stopped_unreached_what(),
                messages::explained_stopped_unreached_means(),
                messages::explained_stopped_unreached_todo(),
            ),
            _ => (
                messages::explained_stopped_failed_what(),
                messages::explained_stopped_failed_means(),
                messages::explained_stopped_failed_todo(),
            ),
        };
        Problem::saying(code, &what, &means, &todo).detailed(self)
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
        let doubled = DoubledWorkflow(WorkflowName::new("orders").unwrap());
        let (unfit, unreached) = (
            InstanceError::unfit("deep"),
            InstanceError::unreached("down"),
        );
        let stops = [
            StopError::asleep(SystemTime::UNIX_EPOCH),
            StopError::lost(),
            StopError::unreached("down"),
            StopError::failed("refused"),
        ];
        let mut problems = vec![
            (misnamed.explain(FAILED), misnamed.to_string()),
            (doubled.explain(FAILED), doubled.to_string()),
            (unfit.explain(FAILED), unfit.to_string()),
            (unreached.explain(FAILED), unreached.to_string()),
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
        let failed = StopError::failed("refused").explain(FAILED);
        let asleep = StopError::asleep(SystemTime::UNIX_EPOCH).explain(FAILED);
        assert_eq!(failed.what(), "An instance failed.");
        assert_eq!(asleep.what(), "An instance sleeps.");
        let lost = StopError::lost().explain(FAILED);
        assert_eq!(lost.what(), "A runner lost an instance to another.");
        let unreached = StopError::unreached("down").explain(FAILED);
        assert_eq!(
            unreached.what(),
            "The steps of an instance could not be recorded or read."
        );
        let unfit = InstanceError::unfit("deep").explain(FAILED);
        assert_eq!(unfit.what(), "An instance's input cannot be written.");
    }
}
