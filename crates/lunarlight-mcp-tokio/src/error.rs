//! Why a program stopped serving before it was told to.

use std::error::Error;
use std::{fmt, io};

/// Why a server could not be served, or not to its end.
///
/// A client that closed the output is none of these: it is
/// [`Ended::Closed`](crate::Ended::Closed).
#[derive(Debug)]
#[non_exhaustive]
pub enum ServeError {
    /// The program's standard streams serve a client already, by another
    /// call that has not returned.
    Taken,
    /// The operating system will not let the process listen for the signals
    /// it stops by.
    Signal(io::Error),
    /// The input could not be read, or not be taken.
    Input(io::Error),
    /// The output could not be written, or not be taken.
    Output(io::Error),
}

impl ServeError {
    /// The error's kind, in `snake_case`: `taken`, `signal`, `input` or
    /// `output`.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Taken => "taken",
            Self::Signal(_) => "signal",
            Self::Input(_) => "input",
            Self::Output(_) => "output",
        }
    }
}

impl fmt::Display for ServeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Taken => "the program's standard streams serve a client already",
            Self::Signal(_) => "the signals to stop by cannot be listened for",
            Self::Input(_) => "the client's messages cannot be read",
            Self::Output(_) => "the client cannot be answered",
        })
    }
}

impl Error for ServeError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Taken => None,
            Self::Signal(error) | Self::Input(error) | Self::Output(error) => Some(error),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_error_says_which_side_failed_and_holds_why() {
        let why = || io::Error::other("why");
        for (error, kind, said) in [
            (ServeError::Signal(why()), "signal", "the signals"),
            (ServeError::Input(why()), "input", "the client's messages"),
            (ServeError::Output(why()), "output", "the client cannot"),
        ] {
            assert_eq!(error.kind(), kind);
            assert!(error.to_string().starts_with(said), "{error}");
            assert_eq!(error.source().unwrap().to_string(), "why");
        }
        let taken = ServeError::Taken;
        assert_eq!(taken.kind(), "taken");
        assert!(taken.to_string().ends_with("serve a client already"));
        assert!(taken.source().is_none());
    }
}
