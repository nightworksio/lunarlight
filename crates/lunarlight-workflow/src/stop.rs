//! Why a run of an instance stopped before its end.

use std::fmt;
use std::time::SystemTime;

use lunarlight_said::Message;
use lunarlight_withheld::Quoted;

use crate::messages;

/// The most characters of a stop's words that are kept: a reason is kept with
/// its instance, in one value of a store with its input, and a service's answer
/// may be as long as it likes.
///
/// The cut is made once the credentials are withheld, and what it leaves is
/// withheld again, which may make it a few characters longer.
pub const MOST_REASON_CHARS: usize = 2048;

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
    /// A record could not be read as what it is to be. An input or a step's
    /// value another version of the application wrote never ends a run so: the
    /// instance waits, as [`Workflows::unread`](crate::Workflows::unread) says.
    Unreadable,
    /// A step was given a name that is no step's.
    Misnamed,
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
/// [`StopError::failed`]. Its words are kept with the failed instance, so every
/// credential in them is withheld when it is made, and no more than
/// [`MOST_REASON_CHARS`] of them are kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StopError {
    reason: StopKind,
    said: Quoted,
    until: Option<SystemTime>,
}

impl StopError {
    /// A stop of kind `reason`, for `said`.
    fn of(reason: StopKind, said: impl fmt::Display) -> Self {
        Self {
            reason,
            said: Quoted::excerpt(&said.to_string(), MOST_REASON_CHARS),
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
            ..Self::of(StopKind::Asleep, messages::reason_asleep())
        }
    }

    /// The runner lost its lease on the instance.
    #[must_use]
    pub fn lost() -> Self {
        Self::of(StopKind::Lost, messages::reason_lost())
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

    /// A step's name is no step's, as `said` says.
    pub(crate) fn misnamed(said: impl fmt::Display) -> Self {
        Self::of(StopKind::Misnamed, said)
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

impl StopError {
    fn message(&self) -> Message<'_> {
        let said = self.said();
        match self.reason {
            StopKind::Failed => messages::stopped_failed(said),
            StopKind::Asleep => messages::stopped_asleep(&messages::reason_asleep()).into_owned(),
            StopKind::Lost => messages::stopped_lost(&messages::reason_lost()).into_owned(),
            StopKind::Unreached => messages::stopped_unreached(said),
            StopKind::Unreadable => messages::stopped_unreadable(said),
            StopKind::Misnamed => messages::stopped_misnamed(said),
        }
    }
}

lunarlight_said::says!(StopError);

impl std::error::Error for StopError {}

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
            (StopError::failed("refused"), "failed", true),
            (StopError::asleep(at), "asleep", false),
            (StopError::lost(), "lost", false),
            (StopError::unreached("no answer"), "unreached", false),
            (StopError::unreadable("damaged"), "unreadable", true),
            (StopError::misnamed("a/b"), "misnamed", true),
        ];
        for (stop, kind, ends) in stops {
            assert_eq!((stop.kind(), stop.reason().ends()), (kind, ends));
            assert!(
                stop.to_string()
                    .starts_with(&format!("the run stopped, {kind}: "))
            );
        }
        assert_eq!(StopError::asleep(at).until(), Some(at));
        assert_eq!(
            lunarlight_said::Says::said(&StopError::failed("refused")).json(),
            r#"{"id":"workflow.stopped.failed","arguments":{"reason":null}}"#
        );
        assert_eq!(
            lunarlight_said::Says::said(&StopError::unreached("no answer")).json(),
            r#"{"id":"workflow.stopped.unreached","arguments":{"reason":null}}"#
        );
        assert_eq!(
            lunarlight_said::Says::said(&StopError::unreadable("damaged")).json(),
            r#"{"id":"workflow.stopped.unreadable","arguments":{"reason":null}}"#
        );
        assert_eq!(
            lunarlight_said::Says::said(&StopError::misnamed("a/b")).json(),
            r#"{"id":"workflow.stopped.misnamed","arguments":{"reason":null}}"#
        );
        assert_eq!(
            lunarlight_said::Says::said(&StopError::asleep(at)).json(),
            r#"{"id":"workflow.stopped.asleep","arguments":{"reason":{"id":"workflow.reason.asleep","arguments":{}}}}"#
        );
        assert_eq!(
            StopError::asleep(at).to_string(),
            "the run stopped, asleep: it sleeps until an instant still to come"
        );
        assert_eq!(
            StopError::asleep(at).said(),
            "it sleeps until an instant still to come"
        );
        assert_eq!(
            lunarlight_said::Says::said(&StopError::lost()).json(),
            r#"{"id":"workflow.stopped.lost","arguments":{"reason":{"id":"workflow.reason.lost","arguments":{}}}}"#
        );
        assert_eq!(
            StopError::lost().to_string(),
            "the run stopped, lost: its runner's lease was taken over, or ran out, while it ran"
        );
        assert_eq!(
            StopError::lost().said(),
            "its runner's lease was taken over, or ran out, while it ran"
        );
        assert_eq!(StopError::lost().until(), None);
    }

    #[test]
    fn a_stop_keeps_its_words_with_every_credential_withheld() {
        let stop = StopError::failed("connect failed: postgres://app:hunter2@db/app");
        assert!(!stop.said().contains("hunter2"));
        assert!(!format!("{stop:?}").contains("hunter2"));
    }

    #[test]
    fn a_stop_keeps_no_more_of_its_words_than_are_kept_of_a_reason() {
        let whole = "\u{e9}".repeat(MOST_REASON_CHARS);
        assert_eq!(StopError::failed(&whole).said(), whole);
        assert_eq!(StopError::failed(format!("{whole}b")).said(), whole);
    }
}
