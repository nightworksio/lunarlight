//! Why a secret could not be read.

use std::fmt;

/// Why a secret could not be read.
///
/// It carries the secret's name, and where a file is involved the file and
/// the reason, and never a value: a secret that could not be read has none,
/// and one given twice is not shown to say so.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SecretError {
    /// No secret has the name.
    Missing {
        /// The name asked for.
        name: String,
    },
    /// The secret is given more than one way, so which is meant is unclear.
    Clashing {
        /// The name asked for.
        name: String,
    },
    /// The file the secret is named in could not be read.
    Unreadable {
        /// The name asked for.
        name: String,
        /// The file.
        path: String,
        /// Why it could not be read.
        reason: String,
    },
}

impl SecretError {
    /// The kind of the error, in `snake_case`: the name it has in every
    /// language, whatever its message is worded as.
    #[must_use]
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Missing { .. } => "missing",
            Self::Clashing { .. } => "clashing",
            Self::Unreadable { .. } => "unreadable",
        }
    }

    /// The name that was asked for.
    #[must_use]
    pub fn name(&self) -> &str {
        match self {
            Self::Missing { name } | Self::Clashing { name } | Self::Unreadable { name, .. } => {
                name
            }
        }
    }
}

impl fmt::Display for SecretError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing { name } => write!(
                f,
                "no secret is named {name}; set it where this platform keeps secrets"
            ),
            Self::Clashing { name } => write!(
                f,
                "{name} is given more than one way, among {name}, {name}_FILE and the secrets directory; keep one"
            ),
            Self::Unreadable { name, path, reason } => {
                write!(
                    f,
                    "{name} is named in {path}, which could not be read: {reason}"
                )
            }
        }
    }
}

impl std::error::Error for SecretError {}

#[cfg(test)]
mod tests;
