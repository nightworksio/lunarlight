//! The instances of an application's workflows: the port each host starts
//! one through and says where one stands.

use std::fmt;

use lunarlight_said::Message;
use lunarlight_withheld::Quoted;

use crate::messages;
use crate::name::{InstanceId, WorkflowName};

/// What asking for an instance came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Started {
    /// It was started, and runs.
    Created,
    /// One of its id was started before, and it stands as it was: started
    /// again under one id, an instance runs once.
    Already,
}

/// Where an instance stands.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Status {
    /// It runs, or is to run as soon as a runner takes it.
    Running,
    /// It sleeps until an instant still to come, between two tries of a
    /// step or in a sleep of its own.
    Waiting,
    /// Someone paused it on a host that pauses one.
    Paused,
    /// It came to its end.
    Done,
    /// It failed, for the reason it keeps, with every credential withheld.
    Failed(Quoted),
    /// Someone ended it on a host that ends one, before its end.
    Ended,
}

impl Status {
    /// Its name, in `snake_case`.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::Running => "running",
            Self::Waiting => "waiting",
            Self::Paused => "paused",
            Self::Done => "done",
            Self::Failed(_) => "failed",
            Self::Ended => "ended",
        }
    }
}

lunarlight_port::port! {
    /// Where an application starts an instance of a workflow, and asks
    /// where one stands: the port each host gives.
    ///
    /// A host with workflows of its own gives its own; any other gives
    /// [`Engine`](crate::Engine), over its store. A handler holds one in
    /// its context, and starts an instance through a typed
    /// [`Flow`](crate::Flow).
    pub trait Instances: Sync {
        /// Starts the instance `id` of `workflow`, whose input is `input`,
        /// written as the workflow's type writes it; or answers
        /// [`Started::Already`] where one of the id was started before.
        ///
        /// # Errors
        ///
        /// [`InstanceError`] where the instances could not be reached, or
        /// the input is more than the host keeps of one.
        fn create(&self, workflow: &WorkflowName, id: &InstanceId, input: Vec<u8>) -> impl Future<Output = Result<Started, InstanceError>> + Send => create_boxed;

        /// Where the instance `id` of `workflow` stands: `None` where none
        /// was started, or it was let go of.
        ///
        /// # Errors
        ///
        /// [`InstanceError`] where the instances could not be reached, or
        /// said what is no status.
        fn status(&self, workflow: &WorkflowName, id: &InstanceId) -> impl Future<Output = Result<Option<Status>, InstanceError>> + Send => status_boxed;
    }

    /// [`Instances`] as a trait object: every `Instances` is one.
    pub trait DynInstances;
}

/// Why an instance was not started, or its status not read, by kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum InstanceErrorKind {
    /// The input cannot be written as its type writes it, or is larger than
    /// the store or the host keeps of one.
    Unfit,
    /// The store or the host the instances are kept in did not answer, or
    /// answered what it is not to.
    Unreached,
}

impl InstanceErrorKind {
    /// The kind's name, in `snake_case`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Unfit => "unfit",
            Self::Unreached => "unreached",
        }
    }
}

/// Why an instance was not started, or its status not read: its kind, and
/// what was said, with every credential withheld.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstanceError {
    reason: InstanceErrorKind,
    said: Quoted,
}

impl InstanceError {
    /// The input cannot be written, as `said` says.
    #[must_use]
    pub fn unfit(said: impl fmt::Display) -> Self {
        Self {
            reason: InstanceErrorKind::Unfit,
            said: Quoted::new(said),
        }
    }

    /// The instances could not be reached, as `said` says.
    #[must_use]
    pub fn unreached(said: impl fmt::Display) -> Self {
        Self {
            reason: InstanceErrorKind::Unreached,
            said: Quoted::new(said),
        }
    }

    /// The error's kind, in `snake_case`: the name of its
    /// [`reason`](Self::reason).
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.reason.name()
    }

    /// Why, as one of a few kinds.
    #[must_use]
    pub const fn reason(&self) -> InstanceErrorKind {
        self.reason
    }

    /// What was said, with every credential withheld.
    #[must_use]
    pub fn said(&self) -> &str {
        self.said.as_str()
    }
}

impl InstanceError {
    fn message(&self) -> Message<'_> {
        match self.reason {
            InstanceErrorKind::Unfit => messages::unfit(self.said()),
            InstanceErrorKind::Unreached => messages::unreached(self.said()),
        }
    }
}

lunarlight_said::says!(InstanceError);

impl std::error::Error for InstanceError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_status_has_its_name() {
        let statuses = [
            Status::Running,
            Status::Waiting,
            Status::Paused,
            Status::Done,
            Status::Failed(Quoted::new("refused")),
            Status::Ended,
        ];
        let names: Vec<&str> = statuses.iter().map(Status::name).collect();
        assert_eq!(
            names,
            ["running", "waiting", "paused", "done", "failed", "ended"]
        );
    }

    #[test]
    fn an_error_says_its_kind_and_withholds_every_credential() {
        let unfit = InstanceError::unfit("too deep");
        assert_eq!(
            (unfit.kind(), unfit.reason()),
            ("unfit", InstanceErrorKind::Unfit)
        );
        assert_eq!(
            unfit.to_string(),
            "the instance's input cannot be written: too deep"
        );
        assert_eq!(
            lunarlight_said::Says::said(&unfit).json(),
            r#"{"id":"workflow.unfit","arguments":{"reason":null}}"#
        );
        let unreached = InstanceError::unreached("postgres://app:hunter2@db/app is down");
        assert_eq!(unreached.kind(), "unreached");
        assert_eq!(
            lunarlight_said::Says::said(&unreached).json(),
            r#"{"id":"workflow.unreached","arguments":{"reason":null}}"#
        );
        assert!(
            unreached
                .to_string()
                .starts_with("the instances could not be reached: ")
        );
        assert!(!unreached.said().contains("hunter2"));
    }
}
