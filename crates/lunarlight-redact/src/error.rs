//! Why a redactor could not be made, and why a value was not read.

use std::fmt;

use crate::drawn::MarkerKey;
use crate::redactor::MOST_VALUES;
use crate::rules::marked::SHORTEST_MARKER;

/// Why a redactor could not be made from the rules it was given.
///
/// Rules are read once, when the redactor is made, so no rule fails while
/// redacting: the one refusal there is [`TooMany`], for a value too large to
/// read. It carries a marker, a rule's name or a pattern's fault, and never a
/// known value or a byte of a key.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum RuleError {
    /// The marker is blank, spans lines, is shorter than 3 bytes, or ends
    /// the way it begins.
    Marker {
        /// The marker that was asked for.
        marker: String,
    },
    /// A shape's pattern is not one that can be read.
    Pattern {
        /// The shape's name.
        name: String,
        /// What is wrong with it.
        reason: String,
    },
    /// The known values are too many, or too long, to be looked for at once.
    Known,
    /// The text that replaces a known value cannot stand in its place: a
    /// marker could not either, or it is not told from another marker, or it
    /// holds a known value. It is not said which, nor what the text is, as it
    /// may hold one.
    Replacement,
    /// The key markers are drawn with is shorter than
    /// [`MarkerKey::SHORTEST`](crate::MarkerKey::SHORTEST) bytes.
    MarkerKey,
}

impl RuleError {
    /// The kind of the error, in `snake_case`: the name it has in every
    /// language, whatever its message is worded as.
    #[must_use]
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Marker { .. } => "marker",
            Self::Pattern { .. } => "pattern",
            Self::Known => "known",
            Self::Replacement => "replacement",
            Self::MarkerKey => "marker_key",
        }
    }
}

impl fmt::Display for RuleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Marker { marker } => write!(
                f,
                "{marker:?} cannot stand in place of a credential; use one line of text, {SHORTEST_MARKER} bytes or more, that does not end the way it or another marker begins, such as [REDACTED]"
            ),
            Self::Pattern { name, reason } => {
                write!(
                    f,
                    "the pattern of the shape {name} cannot be read: {reason}"
                )
            }
            Self::Known => {
                f.write_str("the known values are too many or too long to be looked for at once")
            }
            Self::Replacement => write!(
                f,
                "a text that replaces a known value cannot stand in its place; use one line of text, {SHORTEST_MARKER} bytes or more, that holds no known value and neither begins nor ends as it or another marker does, such as [GONE]"
            ),
            Self::MarkerKey => write!(
                f,
                "the key markers are drawn with is shorter than {} bytes",
                MarkerKey::SHORTEST
            ),
        }
    }
}

impl std::error::Error for RuleError {}

/// Why a value was not redacted: it holds more values than a redactor reads,
/// [`MOST_VALUES`](crate::MOST_VALUES).
///
/// It carries nothing of the value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TooMany;

impl TooMany {
    /// The kind of the error, in `snake_case`: the name it has in every
    /// language, whatever its message is worded as.
    #[must_use]
    pub fn kind(&self) -> &'static str {
        "too_many"
    }
}

impl fmt::Display for TooMany {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "the value holds more than {MOST_VALUES} values, which is more than is read"
        )
    }
}

impl std::error::Error for TooMany {}

#[cfg(test)]
mod tests;
