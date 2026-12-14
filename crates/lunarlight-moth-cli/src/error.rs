//! Why a command cannot be added to a program.

use std::fmt;

/// The names of the commands the program has of its own, whether it offers
/// each or not, which no command of the application's takes: a command of
/// the application's never changes what it means as the program gains a
/// part, and `help` is `clap`'s.
pub const RESERVED: &[&str] = &["help", "job", "jobs", "migrate", "routes", "serve"];

/// Why a command cannot be added to a program.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum CommandError {
    /// A command of the application's is named, or aliased, as one of the
    /// program's own, which [`RESERVED`] lists.
    Reserved {
        /// The name.
        name: String,
    },
    /// Two commands of the application's are named, or aliased, alike.
    Repeated {
        /// The name.
        name: String,
    },
    /// Two lists of migrations have one history, which the program could
    /// not tell apart, and which would be run twice over one record.
    History {
        /// The history.
        history: String,
    },
}

impl CommandError {
    /// The kind of the error, in `snake_case`: the name a caller matches,
    /// whatever its message is worded as.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Reserved { .. } => "reserved",
            Self::Repeated { .. } => "repeated",
            Self::History { .. } => "history",
        }
    }
}

impl fmt::Display for CommandError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Reserved { name } => write!(
                f,
                "the name `{name}` is one of the program's own commands: {}",
                RESERVED.join(", ")
            ),
            Self::Repeated { name } => write!(f, "the program has a command `{name}` already"),
            Self::History { history } => {
                write!(
                    f,
                    "the program has a list of migrations of `{history}` already"
                )
            }
        }
    }
}

impl std::error::Error for CommandError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_error_names_its_kind_and_what_it_was_given() {
        let errors = [
            (
                CommandError::Reserved {
                    name: "serve".to_owned(),
                },
                "reserved",
                "the name `serve` is one of the program's own commands: help, job, jobs, migrate, routes, serve",
            ),
            (
                CommandError::Repeated {
                    name: "seed".to_owned(),
                },
                "repeated",
                "the program has a command `seed` already",
            ),
            (
                CommandError::History {
                    history: "app".to_owned(),
                },
                "history",
                "the program has a list of migrations of `app` already",
            ),
        ];
        for (error, kind, said) in errors {
            assert_eq!(error.kind(), kind);
            assert_eq!(error.to_string(), said);
        }
    }
}
