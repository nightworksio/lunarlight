//! Why a record was not read or changed.

use std::fmt;

use lunarlight_said::Message;
use lunarlight_secret::withheld::Quoted;

use super::Attempts;
use crate::error::StoreError;
use crate::messages;

/// Why a record and bytes do not fit each other.
///
/// A parser's own account of what it could not read may quote the text it
/// was reading, and a record may hold a credential, so the reason is kept
/// as a [`Quoted`], where what reads as one is taken out of it. That is a net
/// and not a licence: a [`Record`](super::Record) hands over no reason that
/// quotes the record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unfit(Quoted);

impl Unfit {
    /// They do not fit, for `reason`.
    #[must_use]
    pub fn new(reason: impl fmt::Display) -> Self {
        Self(Quoted::new(reason))
    }

    /// Why, without any credential the reason quoted.
    #[must_use]
    pub fn reason(&self) -> &str {
        self.0.as_str()
    }
}

impl fmt::Display for Unfit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// A record was not read or changed.
///
/// No variant names the key: a session is kept under its own token as often
/// as not, so a key is no safer to print than a value. The caller knows
/// which key it asked for, and of several by [`place`](Self::place).
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum RecordError {
    /// The store failed, and nothing was written.
    Store(StoreError),
    /// The store did not answer the write, as it says here, and what the key
    /// holds since does not tell whether it was kept: the change was made once
    /// or not at all.
    Unsettled(StoreError),
    /// What the store holds at the key is not a record of the type that was
    /// asked for. Nothing was written.
    Unreadable {
        /// Which of the records it is, counted from 0: 0 for a call about
        /// one.
        place: usize,
        /// Why the bytes are no such record.
        unfit: Unfit,
    },
    /// The record cannot be written as bytes. Nothing was written.
    Unwritable {
        /// Which of the records it is, counted from 0: 0 for a call about
        /// one.
        place: usize,
        /// Why the record has no bytes.
        unfit: Unfit,
    },
    /// Every try lost to another writer, so the record holds what the last
    /// of them wrote, or of several records changed together, one of them
    /// does. Nothing waited between the tries.
    Contended {
        /// How many times the change was tried.
        attempts: Attempts,
    },
    /// What becomes of a list of records was answered as a list of another
    /// length, so it does not say which change is of which record. Nothing
    /// was written, and the change is not asked for again: it is the
    /// caller's own to mend.
    Unmatched {
        /// How many the list is of.
        listed: usize,
        /// How many changes were answered.
        given: usize,
    },
}

impl RecordError {
    /// The error's kind, in `snake_case`: what a caller matches on, whatever
    /// the message is worded as. A store's failure is named by its side.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Store(error) => error.kind(),
            Self::Unsettled(_) => "unsettled",
            Self::Unreadable { .. } => "unreadable",
            Self::Unwritable { .. } => "unwritable",
            Self::Contended { .. } => "contended",
            Self::Unmatched { .. } => "unmatched",
        }
    }

    /// Which record the error is about, where it is about one: its place,
    /// counted from 0, among the keys of
    /// [`Several`](super::Several::keys), and 0 for a call about one record.
    /// The message does not say it, as it says no key.
    #[must_use]
    pub const fn place(&self) -> Option<usize> {
        match self {
            Self::Unreadable { place, .. } | Self::Unwritable { place, .. } => Some(*place),
            Self::Store(_)
            | Self::Unsettled(_)
            | Self::Contended { .. }
            | Self::Unmatched { .. } => None,
        }
    }

    /// That the one record a call is about was not read, for `unfit`.
    pub(super) const fn unreadable(unfit: Unfit) -> Self {
        Self::Unreadable { place: 0, unfit }
    }

    /// That the one record a call is about was not written, for `unfit`.
    pub(super) const fn unwritable(unfit: Unfit) -> Self {
        Self::Unwritable { place: 0, unfit }
    }
}

impl From<StoreError> for RecordError {
    fn from(error: StoreError) -> Self {
        Self::Store(error)
    }
}

impl RecordError {
    fn message(&self) -> Message<'_> {
        match self {
            Self::Store(error) => Message::of(error),
            Self::Unsettled(error) => messages::record_unsettled(error),
            Self::Unreadable { unfit, .. } => messages::record_unreadable(unfit.reason()),
            Self::Unwritable { unfit, .. } => messages::record_unwritable(unfit.reason()),
            Self::Contended { attempts } => messages::record_contended(attempts.get()),
            Self::Unmatched { listed, given } => messages::record_unmatched(*given, *listed),
        }
    }
}

lunarlight_said::says!(RecordError);

impl std::error::Error for RecordError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Store(error) | Self::Unsettled(error) => Some(error),
            Self::Unreadable { .. }
            | Self::Unwritable { .. }
            | Self::Contended { .. }
            | Self::Unmatched { .. } => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::error::Error as _;

    use super::*;
    use crate::testing::a_credential;

    #[test]
    fn each_error_says_what_became_of_the_record() {
        let away = StoreError::unavailable("no answer in 5s");
        let error = RecordError::from(away.clone());
        assert_eq!(error, RecordError::Store(away.clone()));
        assert_eq!(
            error.to_string(),
            "the store could not be reached: no answer in 5s"
        );
        assert_eq!(
            error.source().map(ToString::to_string),
            Some(away.to_string())
        );

        let unsettled = RecordError::Unsettled(away.clone());
        assert_eq!(
            unsettled.to_string(),
            "it is not known whether the record was changed: the store could not be reached: no answer in 5s"
        );
        assert_eq!(
            unsettled.source().map(ToString::to_string),
            Some(away.to_string())
        );

        let unreadable = RecordError::unreadable(Unfit::new("expected a number at byte 3"));
        assert_eq!(
            unreadable.to_string(),
            "what the store holds is not a record of the type asked for: expected a number at byte 3"
        );
        assert!(unreadable.source().is_none());

        let unwritable = RecordError::unwritable(Unfit::new("a map key is not text"));
        assert_eq!(
            unwritable.to_string(),
            "the record cannot be written as bytes: a map key is not text"
        );
        assert!(unwritable.source().is_none());

        let contended = RecordError::Contended {
            attempts: Attempts::DEFAULT,
        };
        assert_eq!(
            contended.to_string(),
            "the record kept changing: each of 3 tries, made one after the other without waiting, lost to another writer"
        );
        assert!(contended.source().is_none());
        let once = RecordError::Contended {
            attempts: Attempts::new(1).unwrap(),
        };
        assert_eq!(
            once.to_string(),
            "the record kept changing: its 1 try lost to another writer"
        );
        let unmatched = RecordError::Unmatched {
            listed: 3,
            given: 2,
        };
        assert_eq!(
            unmatched.to_string(),
            "the changes answered are a list of 2, for a list of 3"
        );
        assert!(unmatched.source().is_none());
        for (error, id) in [
            (unmatched, "store.record.unmatched"),
            (error, "store.failed.unavailable"),
            (unsettled, "store.record.unsettled"),
            (unreadable, "store.record.unreadable"),
            (unwritable, "store.record.unwritable"),
            (contended, "store.record.contended"),
        ] {
            assert_eq!(lunarlight_said::Says::said(&error).id(), id);
        }
    }

    #[test]
    fn each_error_is_named_by_its_kind() {
        for (error, kind) in [
            (
                RecordError::from(StoreError::unavailable("away")),
                "unavailable",
            ),
            (RecordError::from(StoreError::refused("no")), "refused"),
            (
                RecordError::Unsettled(StoreError::unavailable("away")),
                "unsettled",
            ),
            (RecordError::unreadable(Unfit::new("bad")), "unreadable"),
            (RecordError::unwritable(Unfit::new("bad")), "unwritable"),
            (
                RecordError::Contended {
                    attempts: Attempts::DEFAULT,
                },
                "contended",
            ),
            (
                RecordError::Unmatched {
                    listed: 1,
                    given: 0,
                },
                "unmatched",
            ),
        ] {
            assert_eq!(error.kind(), kind, "{error}");
        }
    }

    #[test]
    fn an_error_about_one_record_says_which_and_its_message_does_not() {
        let unfit = || Unfit::new("bad");
        let read = |place| RecordError::Unreadable {
            place,
            unfit: unfit(),
        };
        let written = |place| RecordError::Unwritable {
            place,
            unfit: unfit(),
        };
        assert_eq!(read(2).place(), Some(2));
        assert_eq!(written(1).place(), Some(1));
        assert_eq!(RecordError::unreadable(unfit()), read(0));
        assert_eq!(RecordError::unwritable(unfit()), written(0));
        assert_eq!(read(2).to_string(), read(0).to_string());
        let away = StoreError::unavailable("away");
        for error in [
            RecordError::Store(away.clone()),
            RecordError::Unsettled(away),
            RecordError::Contended {
                attempts: Attempts::DEFAULT,
            },
            RecordError::Unmatched {
                listed: 1,
                given: 2,
            },
        ] {
            assert_eq!(error.place(), None, "{error}");
        }
    }

    #[test]
    fn a_reason_is_kept_as_it_was_given() {
        let unfit = Unfit::new(format_args!("line {} is cut short", 4));
        assert_eq!(unfit.reason(), "line 4 is cut short");
        assert_eq!(unfit.to_string(), "line 4 is cut short");
    }

    #[test]
    fn a_login_a_parser_quotes_is_taken_out() {
        let login = a_credential();
        let unfit = Unfit::new(format_args!("unexpected password={login} at line 1"));
        for error in [
            RecordError::unreadable(unfit.clone()),
            RecordError::unwritable(unfit.clone()),
        ] {
            let said = format!("{error} {error:?} {unfit} {unfit:?} {}", unfit.reason());
            assert!(!said.contains(&login), "{said}");
            assert!(said.contains("[REDACTED"), "{said}");
        }
    }
}
