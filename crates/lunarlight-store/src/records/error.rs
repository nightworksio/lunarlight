//! Why a record was not read or changed.

use std::fmt;

use lunarlight_secret::withheld::Quoted;

use super::Attempts;
use crate::error::StoreError;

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
/// which key it asked for.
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
    Unreadable(Unfit),
    /// The record cannot be written as bytes. Nothing was written.
    Unwritable(Unfit),
    /// Every try lost to another writer, so the record holds what the last
    /// of them wrote. Nothing waited between the tries.
    Contended {
        /// How many times the change was tried.
        attempts: Attempts,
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
            Self::Unreadable(_) => "unreadable",
            Self::Unwritable(_) => "unwritable",
            Self::Contended { .. } => "contended",
        }
    }
}

impl From<StoreError> for RecordError {
    fn from(error: StoreError) -> Self {
        Self::Store(error)
    }
}

impl fmt::Display for RecordError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Store(error) => error.fmt(f),
            Self::Unsettled(error) => {
                write!(f, "it is not known whether the record was changed: {error}")
            }
            Self::Unreadable(unfit) => write!(
                f,
                "what the store holds is not a record of the type asked for: {unfit}"
            ),
            Self::Unwritable(unfit) => {
                write!(f, "the record cannot be written as bytes: {unfit}")
            }
            Self::Contended { attempts } if attempts.get() == 1 => {
                f.write_str("the record kept changing: its 1 try lost to another writer")
            }
            Self::Contended { attempts } => write!(
                f,
                "the record kept changing: each of {attempts} tries, made one after the other without waiting, lost to another writer"
            ),
        }
    }
}

impl std::error::Error for RecordError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Store(error) | Self::Unsettled(error) => Some(error),
            Self::Unreadable(_) | Self::Unwritable(_) | Self::Contended { .. } => None,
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

        let unreadable = RecordError::Unreadable(Unfit::new("expected a number at byte 3"));
        assert_eq!(
            unreadable.to_string(),
            "what the store holds is not a record of the type asked for: expected a number at byte 3"
        );
        assert!(unreadable.source().is_none());

        let unwritable = RecordError::Unwritable(Unfit::new("a map key is not text"));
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
            (RecordError::Unreadable(Unfit::new("bad")), "unreadable"),
            (RecordError::Unwritable(Unfit::new("bad")), "unwritable"),
            (
                RecordError::Contended {
                    attempts: Attempts::DEFAULT,
                },
                "contended",
            ),
        ] {
            assert_eq!(error.kind(), kind, "{error}");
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
            RecordError::Unreadable(unfit.clone()),
            RecordError::Unwritable(unfit.clone()),
        ] {
            let said = format!("{error} {error:?} {unfit} {unfit:?} {}", unfit.reason());
            assert!(!said.contains(&login), "{said}");
            assert!(said.contains("[REDACTED"), "{said}");
        }
    }
}
