//! Why a run of an instance stopped before its end.

use std::fmt;
use std::time::SystemTime;

use lunarlight_secret::withheld::Quoted;

/// Why a run of an instance stopped before its end, by kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum StopKind {
    /// A step's work failed for good, or the workflow said its instance
    /// fails: the instance is failed, with the reason.
    Failed,
    /// A step waits until an instant still to come: the instance goes on
    /// from there once it has come.
    Asleep,
    /// The runner's lease was taken over, or ran out by its clock: another
    /// runner goes on with the instance, and this one does nothing more.
    Lost,
    /// The store or the host the steps are recorded in could not be
    /// reached: a later run goes on from the last step recorded.
    Unreached,
    /// A record, or the instance's input, could not be read as what it is
    /// to be: written by another version of the application. A run answers it
    /// once it came back to it as often as
    /// [`Workflows::unread`](crate::Workflows::unread) says.
    Unreadable,
    /// A step was given a name that is no step's.
    Misnamed,
    /// The application has no workflow of the name the instance was started
    /// for, after as many passes as for what is
    /// [`Unreadable`](Self::Unreadable).
    Unknown,
}

impl StopKind {
    /// The kind's name, in `snake_case`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Failed => "failed",
            Self::Asleep => "asleep",
            Self::Lost => "lost",
            Self::Unreached => "unreached",
            Self::Unreadable => "unreadable",
            Self::Misnamed => "misnamed",
            Self::Unknown => "unknown",
        }
    }

    /// Whether an instance that stopped so is done with for good: failed,
    /// and run no more until it is started anew. One that sleeps, whose
    /// runner lost it, or whose store could not be reached, is run again.
    #[must_use]
    pub const fn ends(self) -> bool {
        !matches!(self, Self::Asleep | Self::Lost | Self::Unreached)
    }
}

/// Why a run of an instance stopped before its end: what a step answers
/// where the workflow cannot go on past it, and what the workflow answers
/// in turn, as `?` hands it on.
///
/// A workflow that fails its instance on its own account answers
/// [`Stop::failed`]. Its words are kept with the failed instance, so every
/// credential in them is withheld when it is made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stop {
    reason: StopKind,
    said: Quoted,
    until: Option<SystemTime>,
}

impl Stop {
    /// A stop of kind `reason`, for `said`.
    fn of(reason: StopKind, said: impl fmt::Display) -> Self {
        Self {
            reason,
            said: Quoted::new(said),
            until: None,
        }
    }

    /// The instance fails, for `reason`: a step that failed for good, or
    /// what the workflow found on its own account.
    #[must_use]
    pub fn failed(reason: impl fmt::Display) -> Self {
        Self::of(StopKind::Failed, reason)
    }

    /// The instance sleeps until `until`: a host whose runner does not wait
    /// so long itself goes on with it once that instant has come.
    #[must_use]
    pub fn asleep(until: SystemTime) -> Self {
        Self {
            until: Some(until),
            ..Self::of(StopKind::Asleep, "it sleeps until an instant still to come")
        }
    }

    /// The runner lost its lease on the instance.
    #[must_use]
    pub fn lost() -> Self {
        Self::of(
            StopKind::Lost,
            "its runner's lease was taken over, or ran out, while it ran",
        )
    }

    /// The store or the host the steps are kept in did not answer, as
    /// `said` says.
    #[must_use]
    pub fn unreached(said: impl fmt::Display) -> Self {
        Self::of(StopKind::Unreached, said)
    }

    /// What was read is not what it is to be, as `said` says: an input, or
    /// a record a host's journal holds, that no version of this crate
    /// wrote.
    #[must_use]
    pub fn unreadable(said: impl fmt::Display) -> Self {
        Self::of(StopKind::Unreadable, said)
    }

    /// The same, after `most` passes that came to it, the last among them.
    pub(crate) fn given_up(self, most: u32) -> Self {
        Self {
            said: Quoted::new(format!("{}, on pass {most} of {most}", self.said)),
            ..self
        }
    }

    /// A step's name is no step's, as `said` says.
    pub(crate) fn misnamed(said: impl fmt::Display) -> Self {
        Self::of(StopKind::Misnamed, said)
    }

    /// The application has no workflow `name`.
    pub(crate) fn unknown(name: impl fmt::Display) -> Self {
        Self::of(
            StopKind::Unknown,
            format!("the application has no workflow `{name}`"),
        )
    }

    /// The error's kind, in `snake_case`: the name of its
    /// [`reason`](Self::reason).
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.reason.name()
    }

    /// Why, as one of a few kinds.
    #[must_use]
    pub const fn reason(&self) -> StopKind {
        self.reason
    }

    /// Why, in words, with every credential withheld.
    #[must_use]
    pub fn said(&self) -> &str {
        self.said.as_str()
    }

    /// The instant an instance that sleeps goes on at.
    #[must_use]
    pub const fn until(&self) -> Option<SystemTime> {
        self.until
    }
}

impl fmt::Display for Stop {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the run stopped, {}: {}", self.kind(), self.said)
    }
}

impl std::error::Error for Stop {}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn each_stop_says_its_kind_and_whether_it_ends_the_instance() {
        let at = SystemTime::UNIX_EPOCH
            .checked_add(Duration::from_secs(60))
            .unwrap();
        let stops = [
            (Stop::failed("refused"), "failed", true),
            (Stop::asleep(at), "asleep", false),
            (Stop::lost(), "lost", false),
            (Stop::unreached("no answer"), "unreached", false),
            (Stop::unreadable("damaged"), "unreadable", true),
            (Stop::misnamed("a/b"), "misnamed", true),
            (Stop::unknown("orders"), "unknown", true),
        ];
        for (stop, kind, ends) in stops {
            assert_eq!((stop.kind(), stop.reason().ends()), (kind, ends));
            assert!(
                stop.to_string()
                    .starts_with(&format!("the run stopped, {kind}: "))
            );
        }
        assert_eq!(Stop::asleep(at).until(), Some(at));
        assert_eq!(Stop::lost().until(), None);
        let unknown = Stop::unknown("orders");
        assert_eq!(unknown.said(), "the application has no workflow `orders`");
    }

    #[test]
    fn a_stop_keeps_its_words_with_every_credential_withheld() {
        let stop = Stop::failed("connect failed: postgres://app:hunter2@db/app");
        assert!(!stop.said().contains("hunter2"));
        assert!(!format!("{stop:?}").contains("hunter2"));
    }
}
