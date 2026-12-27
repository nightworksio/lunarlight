//! A message with its English, and what a type implements to say one.

use std::borrow::Cow;
use std::fmt;

use crate::{Argument, Said};

/// Something a person is told: what was said, and its English.
///
/// Its `Display` writes the English, every argument in it, as whoever holds
/// the value may read them all. What leaves for somebody else is
/// [`Said::json`], or a text put into their language from the
/// [`Said`], and both keep a private argument back. Its `Debug` keeps one
/// back too, and every text, and so shows no English.
#[derive(Clone, PartialEq, Eq)]
pub struct Message<'a> {
    said: Said<'a>,
    english: Cow<'static, str>,
}

impl<'a> Message<'a> {
    /// The message `id`, which says the same every time.
    #[must_use]
    pub const fn plain(id: &'static str, english: &'static str) -> Self {
        Self {
            said: Said::new(id),
            english: Cow::Borrowed(english),
        }
    }

    /// The message `id`, whose English is `english` with its arguments in
    /// it, each of which is then given by its name.
    #[must_use]
    pub const fn new(id: &'static str, english: String) -> Self {
        Self {
            said: Said::new(id),
            english: Cow::Owned(english),
        }
    }

    /// What `error` says, as a message: its id, its arguments and its
    /// English, for an error that says what another crate's does.
    #[must_use]
    pub fn of(error: &'a dyn Says) -> Self {
        Self {
            said: error.said(),
            english: Cow::Owned(error.to_string()),
        }
    }

    /// The same, with the argument `name`, which whoever reads the message
    /// may see.
    #[must_use]
    pub fn public(self, name: &'static str, argument: impl Into<Argument<'a>>) -> Self {
        Self {
            said: self.said.public(name, argument),
            ..self
        }
    }

    /// The same, with the argument `name`, which leaves in no JSON and no
    /// `Debug`.
    #[must_use]
    pub fn private(self, name: &'static str, argument: impl Into<Argument<'a>>) -> Self {
        Self {
            said: self.said.private(name, argument),
            ..self
        }
    }

    /// The English of a message that takes no argument, for as long as the
    /// program runs, and nothing for one that takes any: for a caller that
    /// keeps its sentences as the program has them.
    #[must_use]
    pub const fn fixed(&self) -> Option<&'static str> {
        match self.english {
            Cow::Borrowed(english) => Some(english),
            Cow::Owned(_) => None,
        }
    }

    /// The same message, with every argument its own: for one made of a
    /// value that goes before it does.
    #[must_use]
    pub fn into_owned(self) -> Message<'static> {
        Message {
            said: self.said.into_owned(),
            english: self.english,
        }
    }

    /// The English.
    #[must_use]
    pub fn english(&self) -> &str {
        &self.english
    }
}

impl fmt::Display for Message<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.english)
    }
}

/// What was said, and no English, which holds the private arguments too.
impl fmt::Debug for Message<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.said, f)
    }
}

impl<'a> From<Message<'a>> for Said<'a> {
    fn from(message: Message<'a>) -> Self {
        message.said
    }
}

/// A type a person is told of: its `Display` is the English of what it
/// [`said`](Self::said).
pub trait Says: fmt::Display {
    /// What it says, in no language.
    #[must_use]
    fn said(&self) -> Said<'_>;
}

impl Says for Message<'_> {
    fn said(&self) -> Said<'_> {
        self.said.clone()
    }
}

/// Writes the `Display` and the [`Says`] of a type from its method
/// `message`, which takes `&self` and answers a [`Message`] or a
/// [`Sentence`](crate::Sentence), so that the English and the id can only be of one message.
///
/// ```
/// use lunarlight_said::{Message, Says};
///
/// enum Closed {
///     Early,
///     Late,
/// }
///
/// impl Closed {
///     fn message(&self) -> Message<'_> {
///         match self {
///             Self::Early => Message::plain("acme.closed.early", "the shop opens at eight"),
///             Self::Late => Message::plain("acme.closed.late", "the shop is closed"),
///         }
///     }
/// }
///
/// lunarlight_said::says!(Closed);
///
/// assert_eq!(Closed::Early.to_string(), "the shop opens at eight");
/// assert_eq!(Closed::Late.said().id(), "acme.closed.late");
/// ```
///
/// A type that says one thing, whatever it holds, names the message itself:
///
/// ```
/// use lunarlight_said::{Message, Says};
///
/// struct Closed;
///
/// lunarlight_said::says!(Closed => Message::plain("acme.closed", "the shop is closed"));
///
/// assert_eq!(Closed.to_string(), "the shop is closed");
/// assert_eq!(Closed.said().id(), "acme.closed");
/// ```
#[macro_export]
macro_rules! says {
    ($type:ty => $message:expr) => {
        impl ::std::fmt::Display for $type {
            fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                ::std::fmt::Display::fmt(&$message, f)
            }
        }

        impl $crate::Says for $type {
            fn said(&self) -> $crate::Said<'_> {
                $message.into()
            }
        }
    };
    ($($type:ty),+ $(,)?) => {
        $(
            impl ::std::fmt::Display for $type {
                fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                    ::std::fmt::Display::fmt(&self.message(), f)
                }
            }

            impl $crate::Says for $type {
                fn said(&self) -> $crate::Said<'_> {
                    self.message().into()
                }
            }
        )+
    };
}

#[cfg(test)]
mod tests;
