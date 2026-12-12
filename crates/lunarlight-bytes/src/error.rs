//! Why a read was refused.

use std::fmt;

/// Why a read of a structure was refused.
///
/// It is the kind of fault and nothing else: it holds nothing of the bytes,
/// so it may be printed wherever they may not. A caller that reads a
/// structure of its own most often answers with its own error, which names
/// the structure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Error {
    /// Fewer bytes are left than the read names, or than a field's length
    /// says follow it. Nothing was taken.
    Short,
    /// Bytes are left where the structure was to end.
    Trailing,
}

impl Error {
    /// The error's kind, in `snake_case`: what a caller matches on, whatever
    /// the message is worded as, and what a vector expects.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::Short => "short",
            Self::Trailing => "trailing",
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Short => "fewer bytes are left than a read names",
            Self::Trailing => "bytes are left after the end of the structure",
        })
    }
}

impl std::error::Error for Error {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_error_has_a_kind_and_a_message_without_the_bytes() {
        for (error, kind, message) in [
            (
                Error::Short,
                "short",
                "fewer bytes are left than a read names",
            ),
            (
                Error::Trailing,
                "trailing",
                "bytes are left after the end of the structure",
            ),
        ] {
            assert_eq!(error.kind(), kind);
            assert_eq!(error.to_string(), message);
        }
    }
}
