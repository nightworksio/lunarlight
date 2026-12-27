//! Why a claim was not asked for, kept or let go of.

use std::fmt;

use lunarlight_files::FilesError;

use crate::presence::PresenceError;
use crate::record::{Error, MOST_HOLDER_BYTES};

/// Why a claim could not be asked for, renewed or let go of.
///
/// A claim another holds is no error: [`Taken`](crate::Taken) says so.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ClaimError {
    /// The lifetime is shorter than a millisecond, or longer than a claim
    /// can write.
    Lifetime,
    /// The holder's name is empty, longer than
    /// [`MOST_HOLDER_BYTES`], or holds a control character.
    Holder,
    /// A lifetime passed and no renewal was heard, so another may have the
    /// claim.
    Late,
    /// The files the claim is kept in refused.
    Files(FilesError),
    /// The host made no presence for the holder.
    Presence(PresenceError),
    /// A file that is not a claim stands where one is kept. It is neither
    /// written over nor taken away.
    Foreign {
        /// The file's path, below the root of the files.
        path: String,
        /// Why it is not a claim.
        error: Error,
    },
}

impl ClaimError {
    /// Its kind, in `snake_case`: `lifetime`, `holder`, `late`, `files`,
    /// `presence` or `foreign`.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Lifetime => "lifetime",
            Self::Holder => "holder",
            Self::Late => "late",
            Self::Files(_) => "files",
            Self::Presence(_) => "presence",
            Self::Foreign { .. } => "foreign",
        }
    }
}

impl fmt::Display for ClaimError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Lifetime => {
                f.write_str("a claim holds for a millisecond at least, and for one it can write")
            }
            Self::Holder => write!(
                f,
                "a holder's name is one line of 1 to {MOST_HOLDER_BYTES} bytes"
            ),
            Self::Late => f.write_str("the claim was not renewed within its lifetime"),
            Self::Files(error) => error.fmt(f),
            Self::Presence(error) => error.fmt(f),
            Self::Foreign { path, error } => write!(f, "{path}: {error}"),
        }
    }
}

impl std::error::Error for ClaimError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Files(error) => Some(error),
            Self::Presence(error) => Some(error),
            Self::Foreign { error, .. } => Some(error),
            Self::Lifetime | Self::Holder | Self::Late => None,
        }
    }
}

impl From<FilesError> for ClaimError {
    fn from(error: FilesError) -> Self {
        Self::Files(error)
    }
}

impl From<PresenceError> for ClaimError {
    fn from(error: PresenceError) -> Self {
        Self::Presence(error)
    }
}

#[cfg(test)]
mod tests {
    use std::error::Error as _;

    use lunarlight_files::{Below, FilesErrorKind};

    use super::*;

    #[test]
    fn each_refusal_says_what_and_hands_on_why() {
        let at = Below::new("locks/1").unwrap();
        let refused = FilesError::new(FilesErrorKind::Refused, &at, "a full disk");
        let gone = PresenceError::new("no directory");
        let foreign = ClaimError::Foreign {
            path: "locks/1".to_owned(),
            error: Error::NotAClaim,
        };
        for (error, kind, said, source) in [
            (
                ClaimError::Lifetime,
                "lifetime",
                "a claim holds for a millisecond at least, and for one it can write".to_owned(),
                None,
            ),
            (
                ClaimError::Holder,
                "holder",
                "a holder's name is one line of 1 to 256 bytes".to_owned(),
                None,
            ),
            (
                ClaimError::Late,
                "late",
                "the claim was not renewed within its lifetime".to_owned(),
                None,
            ),
            (
                refused.clone().into(),
                "files",
                refused.to_string(),
                Some(refused.to_string()),
            ),
            (
                gone.clone().into(),
                "presence",
                gone.to_string(),
                Some(gone.to_string()),
            ),
            (
                foreign,
                "foreign",
                "locks/1: the file is not a claim".to_owned(),
                Some(Error::NotAClaim.to_string()),
            ),
        ] {
            assert_eq!(error.kind(), kind);
            assert_eq!(error.to_string(), said);
            assert_eq!(error.source().map(ToString::to_string), source);
        }
    }
}
