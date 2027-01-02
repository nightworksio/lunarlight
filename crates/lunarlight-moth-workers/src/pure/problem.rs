//! Why a call to an object was not answered, why its alarm was not set, why a
//! socket took nothing and why a binding is not there, explained.

use lunarlight_problem::{Code, Explain, Problem};

use super::alarm::AlarmError;
use super::called::CallError;
use super::unbound::Unbound;
use super::unsent::Unsent;

/// What the application of the object answered is explained as its queue's
/// failure is.
impl Explain for CallError {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = match self {
            Self::Failed(failure) => return failure.explain(code),
            Self::Unreached(_) => (
                "A call to an object was not answered.",
                "Whether the object did what it was asked is not known.",
                "Make the call again where the object can tell that it did it already.",
            ),
            Self::Unknown(_) => (
                "An object did not do what it was asked, for a reason this Worker does not know.",
                "The call changed nothing.",
                "Deploy the caller and the object from one version, and read the detail.",
            ),
            Self::Refused(_) => (
                "An object refused a call.",
                "The application of the object was not asked.",
                "Deploy the caller and the object from one version, and let the object take the call.",
            ),
            Self::Unread(_) => (
                "An object's answer to a call is none this Worker reads.",
                "The object may have done what it was asked.",
                "Deploy the caller and the object from one version, and look before the call is made again.",
            ),
        };
        Problem::new(code, what, means, todo).with_detail(&self.to_string())
    }
}

impl Explain for AlarmError {
    fn explain(&self, code: Code) -> Problem {
        let (what, todo) = match self {
            Self::Untimed => (
                "An object's alarm is asked for past the last instant there is.",
                "Set the alarm for an earlier instant.",
            ),
            Self::Storage(_) => (
                "An object's alarm could not be reached.",
                "Try again; if it goes on, look at what the detail says of the object's storage.",
            ),
        };
        Problem::new(
            code,
            what,
            "The object's alarm is as it was, and wakes it no sooner or later for this.",
            todo,
        )
        .with_detail(&self.to_string())
    }
}

impl Explain for Unsent {
    fn explain(&self, code: Code) -> Problem {
        Problem::new(
            code,
            "A connection took nothing of what it was sent.",
            "The client has not received it.",
            "Send it again once the client has opened a connection anew.",
        )
        .with_detail(&self.to_string())
    }
}

impl Explain for Unbound {
    fn explain(&self, code: Code) -> Problem {
        Problem::new(
            code,
            "The application asks for a binding the Worker does not have.",
            "What the application does through it cannot be done.",
            "Add the binding the detail names to the Worker's configuration, and deploy it.",
        )
        .with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_queue::WorkError;
    use lunarlight_withheld::Quoted;

    use super::*;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        HOST = "ACME-9" { status: 500, title: "Not done", docs: "Look at the Worker." }
    }

    /// What the runtime said.
    fn said() -> Quoted {
        Quoted::new("it is gone")
    }

    #[test]
    fn a_call_that_was_not_answered_says_what_may_have_been_done() {
        for (error, what, means, todo) in [
            (
                CallError::Unreached(said()),
                "A call to an object was not answered.",
                "Whether the object did what it was asked is not known.",
                "Make the call again where the object can tell that it did it already.",
            ),
            (
                CallError::Unknown(said()),
                "An object did not do what it was asked, for a reason this Worker does not know.",
                "The call changed nothing.",
                "Deploy the caller and the object from one version, and read the detail.",
            ),
            (
                CallError::Refused(said()),
                "An object refused a call.",
                "The application of the object was not asked.",
                "Deploy the caller and the object from one version, and let the object take the call.",
            ),
            (
                CallError::Unread(said()),
                "An object's answer to a call is none this Worker reads.",
                "The object may have done what it was asked.",
                "Deploy the caller and the object from one version, and look before the call is made again.",
            ),
        ] {
            let problem = error.explain(HOST);
            assert_eq!(problem.code(), HOST);
            assert_eq!(
                (problem.what(), problem.means(), problem.todo()),
                (what, means, todo)
            );
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
    }

    #[test]
    fn what_the_worker_s_runtime_refuses_says_what_to_do() {
        for (problem, what, means, todo) in [
            (
                AlarmError::Untimed.explain(HOST),
                "An object's alarm is asked for past the last instant there is.",
                "The object's alarm is as it was, and wakes it no sooner or later for this.",
                "Set the alarm for an earlier instant.",
            ),
            (
                AlarmError::Storage(said()).explain(HOST),
                "An object's alarm could not be reached.",
                "The object's alarm is as it was, and wakes it no sooner or later for this.",
                "Try again; if it goes on, look at what the detail says of the object's storage.",
            ),
            (
                Unsent::quoting(said()).explain(HOST),
                "A connection took nothing of what it was sent.",
                "The client has not received it.",
                "Send it again once the client has opened a connection anew.",
            ),
            (
                Unbound::named("DB").explain(HOST),
                "The application asks for a binding the Worker does not have.",
                "What the application does through it cannot be done.",
                "Add the binding the detail names to the Worker's configuration, and deploy it.",
            ),
        ] {
            assert_eq!(problem.code(), HOST);
            assert_eq!(
                (problem.what(), problem.means(), problem.todo()),
                (what, means, todo)
            );
            assert!(problem.detail().is_some(), "{what}");
        }
    }

    #[test]
    fn what_the_application_of_the_object_answered_is_explained_as_a_failure() {
        let failure = || WorkError::never("the order is closed");
        assert_eq!(
            CallError::Failed(failure()).explain(HOST),
            failure().explain(HOST)
        );
    }
}
