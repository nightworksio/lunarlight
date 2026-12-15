//! Why the runtime API could not be read, and why a runtime stops.

use std::fmt;

use lunarlight_http::{HttpError, TooLong};

/// Why where the runtime API is, or an invocation it handed over, could not
/// be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum RuntimeError {
    /// `AWS_LAMBDA_RUNTIME_API` is not set, or is empty: the program is not
    /// running as a Lambda function's runtime.
    Unset,
    /// Where the runtime API is said to be is no host and port.
    NotAnAddress,
    /// The invocation's deadline is not a number of milliseconds since the
    /// epoch that an instant can be.
    Deadline,
    /// The invocation's event is longer than is read, as the limit that
    /// held as the client read it names it, which may be less than the
    /// runtime asked for where what sent the request on reads less.
    TooLarge(TooLong),
}

impl RuntimeError {
    /// The kind of the error, in `snake_case`: the name it has in every
    /// language, whatever its message is worded as.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::Unset => "unset",
            Self::NotAnAddress => "not_an_address",
            Self::Deadline => "bad_deadline",
            Self::TooLarge(_) => "too_large",
        }
    }

    /// The most bytes of an event that were read, where it was longer: the
    /// limit that held.
    #[must_use]
    pub const fn most(self) -> Option<usize> {
        match self {
            Self::TooLarge(long) => long.most(),
            _ => None,
        }
    }
}

impl fmt::Display for RuntimeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unset => f.write_str(
                "AWS_LAMBDA_RUNTIME_API is not set, so this is not running as a Lambda function's runtime",
            ),
            Self::NotAnAddress => f.write_str("AWS_LAMBDA_RUNTIME_API names no host and port"),
            Self::Deadline => {
                f.write_str("the invocation's deadline is not a moment in milliseconds")
            }
            Self::TooLarge(long) => write!(
                f,
                "the invocation's event is longer than is read{}",
                long.clause()
            ),
        }
    }
}

/// An event longer than is read, named by the limit that held.
impl From<TooLong> for RuntimeError {
    fn from(long: TooLong) -> Self {
        Self::TooLarge(long)
    }
}

impl std::error::Error for RuntimeError {}

/// Why a runtime stops taking invocations.
///
/// Each is the runtime API's, and a runtime that goes on past one asks a
/// host that is gone or broken: the process ends, and Lambda starts a new
/// one for the next invocation.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Stopped {
    /// The runtime API could not be reached, as the client says.
    Unreachable(HttpError),
    /// The runtime API answered with this status where it hands out an
    /// invocation, or with an error of its own where it takes one's
    /// answer: Lambda's documentation calls a `500` a state the runtime
    /// cannot recover from, and asks it to exit.
    Refused(u16),
    /// The runtime API handed over an invocation without an id a request
    /// can name it by, so it cannot be answered.
    Unidentified,
}

impl Stopped {
    /// The kind of the reason, in `snake_case`: the name it has in every
    /// language, whatever its message is worded as.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Unreachable(_) => "unreachable",
            Self::Refused(_) => "refused",
            Self::Unidentified => "unidentified",
        }
    }
}

impl fmt::Display for Stopped {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreachable(error) => write!(f, "the runtime API could not be reached: {error}"),
            Self::Refused(status) => write!(f, "the runtime API answered {status}"),
            Self::Unidentified => {
                f.write_str("the runtime API handed over an invocation without an id")
            }
        }
    }
}

impl std::error::Error for Stopped {}

#[cfg(test)]
mod tests;
