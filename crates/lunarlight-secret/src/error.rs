//! Why a secret could not be read.

use std::fmt;

use crate::withheld;

/// Why a secret could not be read.
///
/// It carries the secret's name, and where a file or a store is involved
/// why it could not be read, and never a value: a secret that could not be
/// read has none, and one given twice is not shown to say so.
///
/// It is not `#[non_exhaustive]`: these four are every way there is for a
/// secret not to be read, so a match on them needs no arm for another, and
/// one added would be a change each match must answer.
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
    /// The store the secret is kept in did not answer, or answered that it
    /// could not read it: a platform's secret manager, or a vault.
    ///
    /// Not [`Missing`](Self::Missing), because nobody can say whether the
    /// store holds the secret, and a caller that would fall back to another
    /// place for a missing secret must not fall back for this one: the value
    /// it found there would not be the one the store holds.
    Unavailable {
        /// The name asked for.
        name: String,
        /// Why it could not be read, in the store's own words with any
        /// credential they quote withheld.
        reason: String,
    },
}

impl SecretError {
    /// The secret `name` could not be read from the store it is kept in,
    /// for the `reason` the store gives.
    ///
    /// The reason is a service's own words, and a service quotes what it was
    /// asked with, so every credential in it is withheld here, before it can
    /// be shown.
    #[must_use]
    pub fn unavailable(name: impl Into<String>, reason: impl fmt::Display) -> Self {
        Self::Unavailable {
            name: name.into(),
            reason: withheld::withheld_text(&reason.to_string()),
        }
    }

    /// The kind of the error, in `snake_case`: the name it has in every
    /// language, whatever its message is worded as.
    #[must_use]
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Missing { .. } => "missing",
            Self::Clashing { .. } => "clashing",
            Self::Unreadable { .. } => "unreadable",
            Self::Unavailable { .. } => "unavailable",
        }
    }

    /// The name that was asked for.
    #[must_use]
    pub fn name(&self) -> &str {
        match self {
            Self::Missing { name }
            | Self::Clashing { name }
            | Self::Unreadable { name, .. }
            | Self::Unavailable { name, .. } => name,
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
                "{name} is given more than one way, among {name}, {name}_FILE, the secrets directory and the secret store; keep one"
            ),
            Self::Unreadable { name, path, reason } => {
                write!(
                    f,
                    "{name} is named in {path}, which could not be read: {reason}"
                )
            }
            Self::Unavailable { name, reason } => write!(
                f,
                "{name} could not be read where this platform keeps secrets: {reason}"
            ),
        }
    }
}

impl std::error::Error for SecretError {}

#[cfg(test)]
mod tests;
