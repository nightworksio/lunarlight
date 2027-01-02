//! Why a question has no answer.

use std::fmt;
use std::io;

/// Why a question has no answer. None holds what was typed, so none can
/// show a secret.
#[derive(Debug)]
#[non_exhaustive]
pub enum PromptError {
    /// The input ended before the question was answered: the person
    /// pressed the key that ends it, or a script handed fewer answers than
    /// it was asked.
    Closed,
    /// The answer is longer than [`MOST_ANSWER`](crate::MOST_ANSWER) bytes.
    TooLong,
    /// The answer is not UTF-8.
    NotText,
    /// The question was answered with none of what it takes, as often as
    /// it is asked.
    Wrong,
    /// A choice was asked between nothing.
    NoChoices,
    /// A choice was asked whose default is none of the choices.
    NoDefault,
    /// A secret was asked where the standard input is no terminal, and the
    /// program did not say that it may be read there as a line.
    NoTerminal,
    /// The terminal's echo could not be turned off, so the secret was not
    /// asked: it would have been shown as it was typed.
    Echoing,
    /// The question could not be written, or its answer read.
    Failed(io::Error),
}

impl PromptError {
    /// Its kind, in `snake_case`: `closed`, `too_long`, `not_text`,
    /// `wrong`, `no_choices`, `no_default`, `no_terminal`, `echoing` or
    /// `failed`.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Closed => "closed",
            Self::TooLong => "too_long",
            Self::NotText => "not_text",
            Self::Wrong => "wrong",
            Self::NoChoices => "no_choices",
            Self::NoDefault => "no_default",
            Self::NoTerminal => "no_terminal",
            Self::Echoing => "echoing",
            Self::Failed(_) => "failed",
        }
    }
}

impl fmt::Display for PromptError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Closed => f.write_str("the input ended before the question was answered"),
            Self::TooLong => write!(f, "the answer is longer than {} bytes", crate::MOST_ANSWER),
            Self::NotText => f.write_str("the answer is not UTF-8"),
            Self::Wrong => f.write_str("the question was not answered with what it takes"),
            Self::NoChoices => f.write_str("there is nothing to choose from"),
            Self::NoDefault => f.write_str("the default is none of the choices"),
            Self::NoTerminal => {
                f.write_str("a secret is typed at a terminal, and the standard input is none")
            }
            Self::Echoing => f.write_str(
                "the terminal's echo could not be turned off, so the secret was not asked",
            ),
            Self::Failed(error) => write!(f, "the question could not be asked: {error}"),
        }
    }
}

impl std::error::Error for PromptError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Failed(error) => Some(error),
            _ => None,
        }
    }
}

impl From<io::Error> for PromptError {
    fn from(error: io::Error) -> Self {
        Self::Failed(error)
    }
}
