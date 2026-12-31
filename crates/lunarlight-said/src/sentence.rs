//! A message whoever reads it may read whole.

use std::fmt;

use crate::{
    Argument, ByteSize, Decimal, Instant, Lasting, List, Message, Name, Phrase, Said, Says, Whole,
};

mod sealed {
    /// What keeps [`Open`](super::Open) to the types of this crate.
    pub trait Sealed {}
}

/// A value a [`Sentence`] takes: of a type that holds nothing its reader may
/// not see. A [`Said`] and a [`Message`] are none, since an argument within
/// them may be private, and another sentence is one.
///
/// No other crate implements it, so none can say of a type of its own that
/// it holds nothing private where it does.
pub trait Open: sealed::Sealed {}

/// Marks each type as one a sentence takes.
macro_rules! open {
    ($($open:ty),+ $(,)?) => {
        $(
            impl sealed::Sealed for $open {}
            impl Open for $open {}
        )+
    };
}

open!(
    &str,
    String,
    Phrase<'_>,
    Whole,
    Decimal<'_>,
    Instant<'_>,
    Lasting,
    ByteSize,
    List<'_>,
    Name,
    &Sentence<'_>,
);

/// A message with no private argument, however deep: one that leaves the
/// program in English as it is, such as what a problem's document says to
/// whoever called.
///
/// The English of a [`Message`] holds its private arguments too, and a text
/// cannot be told from the values in it afterwards. So what writes the
/// English for a stranger takes a sentence, and a message is none: a value
/// that is private has no way into one, and code that gives it one does not
/// compile.
///
/// ```compile_fail
/// use lunarlight_said::Sentence;
///
/// let path = "/run/secrets/smtp";
/// let todo = Sentence::new("acme.todo", format!("Look at {path}.")).private("path", path);
/// ```
///
/// Nor does a message within it, whose own arguments may be private:
///
/// ```compile_fail
/// use lunarlight_said::{Message, Says, Sentence};
///
/// let because = Message::new("acme.because", "it is gone".to_owned()).private("path", "/run");
/// let what = Sentence::new("acme.what", because.to_string()).public("because", because.said());
/// ```
///
/// Another sentence is taken:
///
/// ```
/// use lunarlight_said::{Says, Sentence};
///
/// let because = Sentence::plain("acme.because", "it is closed");
/// let what = Sentence::new("acme.what", format!("Not sent: {because}.")).public("because", &because);
/// assert!(what.said().is_open());
/// ```
#[derive(Clone, PartialEq, Eq)]
pub struct Sentence<'a>(Message<'a>);

impl<'a> Sentence<'a> {
    /// The sentence `id`, which says the same every time.
    #[must_use]
    pub const fn plain(id: &'static str, english: &'static str) -> Self {
        Self(Message::plain(id, english))
    }

    /// The sentence `id`, whose English is `english` with its arguments in
    /// it, each of which is then given by its name.
    #[must_use]
    pub const fn new(id: &'static str, english: String) -> Self {
        Self(Message::new(id, english))
    }

    /// The same, with the argument `name`.
    #[must_use]
    pub fn public(self, name: &'static str, argument: impl Open + Into<Argument<'a>>) -> Self {
        Self(self.0.public(name, argument))
    }

    /// `message` as a sentence, or nothing where it has a private argument
    /// or one that was withheld, a message's within it too: for one whose
    /// arguments are known when the program runs and not before.
    #[must_use]
    pub fn of(message: Message<'a>) -> Option<Self> {
        message.said().is_open().then_some(Self(message))
    }

    /// The English of a sentence that takes no argument, as
    /// [`Message::fixed`] answers it.
    #[must_use]
    pub const fn fixed(&self) -> Option<&'static str> {
        self.0.fixed()
    }

    /// The same sentence, with every argument its own.
    #[must_use]
    pub fn into_owned(self) -> Sentence<'static> {
        Sentence(self.0.into_owned())
    }

    /// The English.
    #[must_use]
    pub fn english(&self) -> &str {
        self.0.english()
    }
}

impl fmt::Display for Sentence<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

/// What was said, as a [`Message`] shows it.
impl fmt::Debug for Sentence<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.0, f)
    }
}

impl Says for Sentence<'_> {
    fn said(&self) -> Said<'_> {
        self.0.said()
    }
}

impl<'a> From<Sentence<'a>> for Message<'a> {
    fn from(sentence: Sentence<'a>) -> Self {
        sentence.0
    }
}

impl<'a> From<Sentence<'a>> for Said<'a> {
    fn from(sentence: Sentence<'a>) -> Self {
        sentence.0.into()
    }
}

impl<'a> From<&'a Sentence<'_>> for Argument<'a> {
    fn from(sentence: &'a Sentence<'_>) -> Self {
        Self::Said(sentence.said())
    }
}

#[cfg(test)]
mod tests;
