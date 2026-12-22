//! Why a stage was not committed.

use std::fmt;

use lunarlight_files::FilesError;

/// Why a [`Stage`](crate::Stage) was not committed. Nothing of it was
/// written: a stage lands whole, as one commit, or not at all.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// The branch holds other than the stage expected: a file is there
    /// where none was expected, is gone, or is at another revision than the
    /// one named. What is there is read again before the stage is tried
    /// again.
    Conflict {
        /// Every path that broke its expectation, below the handle's root,
        /// in the order the stage named them.
        paths: Vec<String>,
    },
    /// The stage could not be written at all, as the files port refuses a
    /// call: a path the handle keeps for its own, a file on the way to
    /// another, a branch that is not there, or the forge's refusal.
    Refused(FilesError),
}

impl Error {
    /// The error's kind, in `snake_case`: `conflict`, or the kind of the
    /// refusal, as [`FilesError::kind`] names it.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Conflict { .. } => "conflict",
            Self::Refused(refused) => refused.kind(),
        }
    }

    /// Every path that broke its expectation: none where the stage was
    /// refused for another reason.
    #[must_use]
    pub fn paths(&self) -> &[String] {
        match self {
            Self::Conflict { paths } => paths,
            Self::Refused(_) => &[],
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Conflict { paths } => write!(
                f,
                "the branch holds other than the stage expected at {}",
                paths.join(", ")
            ),
            Self::Refused(refused) => write!(f, "the stage was refused: {refused}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Conflict { .. } => None,
            Self::Refused(refused) => Some(refused),
        }
    }
}

impl From<FilesError> for Error {
    fn from(refused: FilesError) -> Self {
        Self::Refused(refused)
    }
}

#[cfg(test)]
mod tests {
    use std::error::Error as _;

    use lunarlight_files::{Below, FilesErrorKind};

    use super::*;

    #[test]
    fn a_conflict_names_every_path_and_has_its_kind() {
        let conflict = Error::Conflict {
            paths: vec!["a/b".to_owned(), "c".to_owned()],
        };
        assert_eq!(conflict.kind(), "conflict");
        assert_eq!(conflict.paths(), ["a/b", "c"]);
        assert_eq!(
            conflict.to_string(),
            "the branch holds other than the stage expected at a/b, c"
        );
        assert!(conflict.source().is_none());
    }

    #[test]
    fn a_refusal_has_the_kind_of_what_refused_it_and_names_no_path() {
        let path = Below::new("state/kept").unwrap();
        let refused = FilesError::new(FilesErrorKind::Escaped, &path, "a link");
        let error = Error::from(refused.clone());
        assert_eq!(error, Error::Refused(refused.clone()));
        assert_eq!(error.kind(), "escaped");
        assert_eq!(error.paths(), [] as [String; 0]);
        assert_eq!(
            error.to_string(),
            format!("the stage was refused: {refused}")
        );
        assert_eq!(
            error.source().map(ToString::to_string),
            Some(refused.to_string())
        );
    }
}
