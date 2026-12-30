//! Why a build failed, in words that hold no secret.

use std::any::Any;
use std::error::Error;
use std::fmt;

/// Why a build failed, in words written in the application's source.
///
/// A host writes no other error of a build on its console: its words may
/// quote whatever a binding or a port answered, a key or a token among
/// them. Words that are `&'static str` were written before anything was
/// answered, so they hold none, and a host writes them after its own line
/// that the application could not be built.
///
/// A build answers it as its error, or boxed as `Box<dyn Error>`, with or
/// without `Send` and `Sync`, so that `?` passes it on as any other.
///
/// ```
/// use lunarlight_moth_fetch_handler::{Told, told};
///
/// let failed: Box<dyn std::error::Error> = Told::new("the provider's metadata is unread").into();
/// assert_eq!(told(&failed), Some("the provider's metadata is unread"));
/// assert_eq!(told(&String::from("a key, 7f3a")), None);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Told {
    why: &'static str,
}

impl Told {
    /// That a build failed, as `why` says.
    #[must_use]
    pub const fn new(why: &'static str) -> Self {
        Self { why }
    }

    /// Why the build failed.
    #[must_use]
    pub const fn why(&self) -> &'static str {
        self.why
    }
}

impl fmt::Display for Told {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.why)
    }
}

impl Error for Told {}

/// What `error`, the error of a build, tells of why it failed: the words
/// of the [`Told`] it is, or that it holds boxed, and nothing for any other
/// error, whatever its words are.
#[must_use]
pub fn told<E: 'static>(error: &E) -> Option<&'static str> {
    let error: &dyn Any = error;
    if let Some(told) = error.downcast_ref::<Told>() {
        return Some(told.why);
    }
    let boxed: &dyn Error = if let Some(boxed) = error.downcast_ref::<Box<dyn Error>>() {
        &**boxed
    } else if let Some(boxed) = error.downcast_ref::<Box<dyn Error + Send>>() {
        &**boxed
    } else {
        &**error.downcast_ref::<Box<dyn Error + Send + Sync>>()?
    };
    boxed.downcast_ref::<Told>().map(Told::why)
}

#[cfg(test)]
mod tests;
