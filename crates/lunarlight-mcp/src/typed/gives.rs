//! What a tool gives, and how it fails.

use std::any::type_name;
use std::error::Error;
use std::fmt;

use lunarlight_typed::{Described, Typed};
use serde::Serialize;

use crate::content::{Content, ToolResult};

/// What a client reads of a tool that failed for a reason it is not told.
const FAILED: &str = "The tool failed.";

/// What a tool answers with: nothing, a text, a [`Structured`] value, a
/// [`ToolResult`] of any blocks the protocol has, or a `Result` of one of
/// these and a [`ToolError`].
pub trait Gives {
    /// The type of the value it promises a client, where it promises one:
    /// the tool is listed with its schema.
    fn promises() -> Option<Described>;

    /// It, as the protocol gives it.
    ///
    /// # Errors
    ///
    /// The [`ToolError`] the tool failed with, or one that says it could not
    /// be written.
    fn given(self) -> Result<ToolResult, ToolError>;
}

/// As it is.
impl Gives for ToolResult {
    fn promises() -> Option<Described> {
        None
    }

    fn given(self) -> Result<ToolResult, ToolError> {
        Ok(self)
    }
}

/// No block, for a tool that has nothing to say but that it is done.
impl Gives for () {
    fn promises() -> Option<Described> {
        None
    }

    fn given(self) -> Result<ToolResult, ToolError> {
        Ok(ToolResult::new(Vec::new()))
    }
}

/// One block of text.
impl Gives for String {
    fn promises() -> Option<Described> {
        None
    }

    fn given(self) -> Result<ToolResult, ToolError> {
        Ok(ToolResult::new(vec![Content::text(&self)]))
    }
}

/// One block of text.
impl Gives for &'static str {
    fn promises() -> Option<Described> {
        None
    }

    fn given(self) -> Result<ToolResult, ToolError> {
        Ok(ToolResult::new(vec![Content::text(self)]))
    }
}

/// What a tool that did not fail gives.
impl<G: Gives> Gives for Result<G, ToolError> {
    fn promises() -> Option<Described> {
        G::promises()
    }

    fn given(self) -> Result<ToolResult, ToolError> {
        self?.given()
    }
}

/// A value of a type of the application's, which a program reads: the tool
/// is listed with [`Typed::SCHEMA`] as what it gives, and each value is held
/// to it before it is sent.
///
/// Its JSON is given as a text too, as the protocol asks, for a client that
/// reads texts alone.
#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Structured<T>(pub T);

/// The type it holds alone: its value may carry a credential.
impl<T> fmt::Debug for Structured<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Structured({})", type_name::<T>())
    }
}

impl<T: Typed + Serialize> Gives for Structured<T> {
    fn promises() -> Option<Described> {
        Some(Described::of::<T>())
    }

    fn given(self) -> Result<ToolResult, ToolError> {
        let written = serde_json::to_string(&self.0)?;
        Ok(ToolResult::new(vec![Content::text(&written)]).structured(&written))
    }
}

/// Why a tool failed.
///
/// A client is told that it did, and no more, unless the application says
/// what: an error's own words are its library's, and may quote a query, a
/// path or a credential. So `?` on any error makes one that is
/// [`hidden`](Self::hidden), whose words go to the application's log, past
/// its redactor, and [`shown`](Self::shown) makes one of words the
/// application wrote for the assistant to read and correct itself by.
///
/// ```
/// use lunarlight_mcp::typed::ToolError;
///
/// async fn seats(flight: &str) -> Result<String, ToolError> {
///     let number: u16 = match flight.strip_prefix("KL") {
///         Some(number) => number.parse()?,
///         None => return Err(ToolError::shown("A flight is named as `KL1234` is.")),
///     };
///     Ok(format!("{number} has three seats left."))
/// }
/// ```
pub struct ToolError(Why);

/// Whether its words are the client's to read.
enum Why {
    Shown(String),
    Hidden(Box<dyn Error + Send + Sync>),
}

impl ToolError {
    /// A failure whose client reads `text`, and an assistant with it.
    #[must_use]
    pub fn shown(text: impl Into<String>) -> Self {
        Self(Why::Shown(text.into()))
    }

    /// A failure whose client reads that the tool failed, and whose log says
    /// `error`: an error, or a text.
    #[must_use]
    pub fn hidden(error: impl Into<Box<dyn Error + Send + Sync>>) -> Self {
        Self(Why::Hidden(error.into()))
    }

    /// Its kind, in `snake_case`: `shown` where its client reads its words, and
    /// `hidden` where the log alone does.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self.0 {
            Why::Shown(_) => "shown",
            Why::Hidden(_) => "hidden",
        }
    }

    /// What its client reads, where it reads anything.
    #[must_use]
    pub const fn text(&self) -> Option<&str> {
        match &self.0 {
            Why::Shown(text) => Some(text.as_str()),
            Why::Hidden(_) => None,
        }
    }

    /// What its log says, where its client reads nothing. Its words are a
    /// library's, which may quote a credential, so a log redacts them.
    #[must_use]
    pub fn error(&self) -> Option<&(dyn Error + 'static)> {
        match &self.0 {
            Why::Shown(_) => None,
            Why::Hidden(error) => Some(&**error),
        }
    }

    /// What the tool gives its client: that it failed, in the words it is
    /// [`shown`](Self::shown) or in none of the error's.
    #[must_use]
    pub fn told(&self) -> ToolResult {
        ToolResult::new(vec![Content::text(self.text().unwrap_or(FAILED))]).failed()
    }
}

/// An error whose words no client reads.
impl<E: Error + Send + Sync + 'static> From<E> for ToolError {
    fn from(error: E) -> Self {
        Self::hidden(error)
    }
}

/// Whether its client reads its words, and none of them.
impl fmt::Debug for ToolError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ToolError({})", self.kind())
    }
}

#[cfg(test)]
mod tests;
