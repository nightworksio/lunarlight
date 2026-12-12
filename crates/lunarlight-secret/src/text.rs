//! A text that may carry secrets, kept in pieces so the secret ones are never
//! shown.

use std::fmt;

use serde::{Serialize, Serializer};
use zeroize::Zeroizing;

use crate::secret::Secret;

/// One piece of a [`SecretText`]: plain, or a secret.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Segment {
    /// Plain text.
    Plain(String),
    /// A secret, redacted wherever the text is shown.
    Secret(Secret<String>),
}

/// A text that may carry secrets: a URL or a header value.
///
/// It is kept as its pieces rather than as one string, so showing it never
/// has to find the secret in it again: `Bot ` stays readable and the token
/// after it is redacted, with nothing guessed. Its `Debug`, its `Display` and
/// its `Serialize` write the redacted text, and the text with its values
/// leaves only through [`SecretText::expose`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SecretText(Vec<Segment>);

impl SecretText {
    /// The plain text `text`.
    #[must_use]
    pub fn plain(text: impl Into<String>) -> Self {
        Self(vec![Segment::Plain(text.into())])
    }

    /// The secret `secret`, alone.
    #[must_use]
    pub fn secret(secret: Secret<String>) -> Self {
        Self(vec![Segment::Secret(secret)])
    }

    /// The text followed by the plain `text`.
    #[must_use]
    pub fn then(mut self, text: impl Into<String>) -> Self {
        self.0.push(Segment::Plain(text.into()));
        self
    }

    /// The text followed by `secret`.
    #[must_use]
    pub fn then_secret(mut self, secret: Secret<String>) -> Self {
        self.0.push(Segment::Secret(secret));
        self
    }

    /// The text with every secret's value, for the adapter that sends it.
    ///
    /// The text is zeroed when it is dropped, as each secret in it is. It is
    /// built in a buffer of its whole length, so no shorter copy of it is
    /// left behind by a buffer that grew.
    #[must_use]
    pub fn expose(&self) -> Zeroizing<String> {
        let pieces = || {
            self.0.iter().map(|segment| match segment {
                Segment::Plain(text) => text.as_str(),
                Segment::Secret(secret) => secret.expose().as_str(),
            })
        };
        let mut text = Zeroizing::new(String::with_capacity(pieces().map(str::len).sum()));
        for piece in pieces() {
            text.push_str(piece);
        }
        text
    }

    /// The text with every secret redacted.
    #[must_use]
    pub fn redacted(&self) -> String {
        self.to_string()
    }

    /// The text with what `stand_in` answers for each secret written in its
    /// place, and every plain piece as it is.
    ///
    /// [`SecretText::redacted`] writes each secret as it redacts itself, by
    /// its name where it has one. A text shown where a name would mislead,
    /// or where nothing of a secret may stand, writes its own stand-in: the
    /// bare marker, or nothing at all. Whatever `stand_in` answers is
    /// written, so one that hands back a secret's value writes it, and says
    /// so with the `expose` it calls.
    #[must_use]
    pub fn redacted_with<S: AsRef<str>>(
        &self,
        mut stand_in: impl FnMut(&Secret<String>) -> S,
    ) -> String {
        let mut text = String::new();
        for segment in &self.0 {
            match segment {
                Segment::Plain(plain) => text.push_str(plain),
                Segment::Secret(secret) => text.push_str(stand_in(secret).as_ref()),
            }
        }
        text
    }

    /// The pieces of the text.
    #[must_use]
    pub fn segments(&self) -> &[Segment] {
        &self.0
    }
}

/// The redacted text, so a URL written into a message with `{}` shows where
/// it went and not what it was signed with.
impl fmt::Display for SecretText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.iter().try_for_each(|segment| match segment {
            Segment::Plain(text) => f.write_str(text),
            Segment::Secret(secret) => fmt::Display::fmt(secret, f),
        })
    }
}

/// Serialises the redacted text, as one string. The text with its values is
/// serialised only by a caller that hands a serialiser what
/// [`SecretText::expose`] answers.
impl Serialize for SecretText {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl From<&str> for SecretText {
    fn from(text: &str) -> Self {
        Self::plain(text)
    }
}

impl From<String> for SecretText {
    fn from(text: String) -> Self {
        Self::plain(text)
    }
}

impl From<Secret<String>> for SecretText {
    fn from(secret: Secret<String>) -> Self {
        Self::secret(secret)
    }
}

#[cfg(test)]
mod tests;
