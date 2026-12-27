//! Why a definition was not written, and why a program was not installed,
//! asked after or taken away.

use std::fmt;

use lunarlight_files::FilesError;
use lunarlight_secret::withheld::Quoted;

use crate::commands::{CommandsError, Program};

/// Why a definition was not written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Error {
    /// A [`Name`](crate::Name) is not one every manager takes.
    Name,
    /// The manager has no way to do what is asked, so nothing is written
    /// that would leave it out in silence.
    Unsaid {
        /// What it cannot do: `account`, `output`, `restart` or `variable`.
        what: &'static str,
    },
    /// A value holds what the definition has no spelling for, such as a
    /// line's end in a path.
    Unwritable {
        /// Which: `account`, `argument`, `description`, `directory`,
        /// `length`, `output`, `person`, `program` or `variable`.
        what: &'static str,
    },
    /// A path is not absolute: a manager starts in no directory of the
    /// caller's.
    Relative {
        /// Which: `directory`, `output` or `program`.
        what: &'static str,
    },
}

impl Error {
    /// Its kind, in `snake_case`: `name`, `unsaid`, `unwritable` or
    /// `relative`.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Name => "name",
            Self::Unsaid { .. } => "unsaid",
            Self::Unwritable { .. } => "unwritable",
            Self::Relative { .. } => "relative",
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Name => f.write_str("the name is not one every manager takes"),
            Self::Unsaid { what } => write!(f, "the manager has no way to set the `{what}`"),
            Self::Unwritable { what } => {
                write!(f, "the definition has no spelling for the `{what}`")
            }
            Self::Relative { what } => write!(f, "the `{what}` is not an absolute path"),
        }
    }
}

impl std::error::Error for Error {}

/// Why a program was not installed, asked after or taken away.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum DaemonError {
    /// Its definition was not written.
    Definition(Error),
    /// The files the definitions are kept in refused.
    Files(FilesError),
    /// The manager's program could not be run.
    Commands(CommandsError),
    /// Something of somebody else's stands under the name. It is left as it
    /// is.
    Foreign {
        /// Where: a file's path, or the task's.
        place: String,
    },
    /// The definition is the caller's own, and somebody changed it since. It
    /// is left as it is, unless
    /// [`replacing_changes`](crate::Installer::replacing_changes) says
    /// otherwise.
    Changed {
        /// The file's path.
        place: String,
    },
    /// The manager refused.
    Refused {
        /// The program that was run.
        program: Program,
        /// The status it ended with, where it ended by itself.
        status: Option<i32>,
        /// What it said, with any credential withheld.
        said: Quoted,
    },
    /// The program was told to stop and did not, for as long as was waited.
    Running,
}

impl DaemonError {
    /// Its kind, in `snake_case`: `definition`, `files`, `commands`,
    /// `foreign`, `changed`, `refused` or `running`.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Definition(_) => "definition",
            Self::Files(_) => "files",
            Self::Commands(_) => "commands",
            Self::Foreign { .. } => "foreign",
            Self::Changed { .. } => "changed",
            Self::Refused { .. } => "refused",
            Self::Running => "running",
        }
    }
}

impl fmt::Display for DaemonError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Definition(error) => error.fmt(f),
            Self::Files(error) => error.fmt(f),
            Self::Commands(error) => error.fmt(f),
            Self::Foreign { place } => write!(f, "{place} is somebody else's"),
            Self::Changed { place } => write!(f, "{place} was changed since it was written"),
            Self::Refused {
                program,
                status,
                said,
            } => {
                write!(f, "`{program}` refused")?;
                if let Some(status) = status {
                    write!(f, " with {status}")?;
                }
                if said.as_str().is_empty() {
                    return Ok(());
                }
                write!(f, ": {said}")
            }
            Self::Running => f.write_str("the program did not stop"),
        }
    }
}

impl std::error::Error for DaemonError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Definition(error) => Some(error),
            Self::Files(error) => Some(error),
            Self::Commands(error) => Some(error),
            _ => None,
        }
    }
}

impl From<Error> for DaemonError {
    fn from(error: Error) -> Self {
        Self::Definition(error)
    }
}

impl From<FilesError> for DaemonError {
    fn from(error: FilesError) -> Self {
        Self::Files(error)
    }
}

impl From<CommandsError> for DaemonError {
    fn from(error: CommandsError) -> Self {
        Self::Commands(error)
    }
}

#[cfg(test)]
mod tests {
    use std::error::Error as _;

    use lunarlight_files::{Below, FilesErrorKind};

    use super::*;

    #[test]
    fn each_refusal_of_a_definition_says_what() {
        for (error, kind, said) in [
            (
                Error::Name,
                "name",
                "the name is not one every manager takes",
            ),
            (
                Error::Unsaid { what: "output" },
                "unsaid",
                "the manager has no way to set the `output`",
            ),
            (
                Error::Unwritable { what: "argument" },
                "unwritable",
                "the definition has no spelling for the `argument`",
            ),
            (
                Error::Relative { what: "program" },
                "relative",
                "the `program` is not an absolute path",
            ),
        ] {
            assert_eq!((error.kind(), error.to_string().as_str()), (kind, said));
        }
    }

    #[test]
    fn each_refusal_says_what_and_hands_on_why() {
        let at = Below::new("acme.service").unwrap();
        let full = FilesError::new(FilesErrorKind::Refused, &at, "a full disk");
        let missing = CommandsError::new(Program::Systemctl, "not found");
        let refused = |status, said: &str| DaemonError::Refused {
            program: Program::Launchctl,
            status,
            said: Quoted::new(said),
        };
        let place = "/etc/systemd/system/acme.service".to_owned();
        for (error, kind, said, source) in [
            (
                Error::Name.into(),
                "definition",
                Error::Name.to_string(),
                Some(Error::Name.to_string()),
            ),
            (
                full.clone().into(),
                "files",
                full.to_string(),
                Some(full.to_string()),
            ),
            (
                missing.clone().into(),
                "commands",
                missing.to_string(),
                Some(missing.to_string()),
            ),
            (
                DaemonError::Foreign {
                    place: place.clone(),
                },
                "foreign",
                format!("{place} is somebody else's"),
                None,
            ),
            (
                DaemonError::Changed {
                    place: place.clone(),
                },
                "changed",
                format!("{place} was changed since it was written"),
                None,
            ),
            (
                refused(Some(5), "Input/output error"),
                "refused",
                "`launchctl` refused with 5: Input/output error".to_owned(),
                None,
            ),
            (
                refused(None, ""),
                "refused",
                "`launchctl` refused".to_owned(),
                None,
            ),
            (
                DaemonError::Running,
                "running",
                "the program did not stop".to_owned(),
                None,
            ),
        ] {
            assert_eq!(error.kind(), kind);
            assert_eq!(error.to_string(), said);
            assert_eq!(error.source().map(ToString::to_string), source);
        }
    }
}
