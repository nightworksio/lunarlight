//! A text that may carry secrets, kept in pieces so the secret ones are never
//! shown.

use std::cmp::Reverse;
use std::fmt;

use serde::{Serialize, Serializer};
use zeroize::Zeroizing;

use crate::bound::{Bound, Carried};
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

    /// `text`, alone: a secret where `secret` says it is one, and plain
    /// where it does not. A value written from several, a header's lines
    /// joined or a parameter read out of one, is a secret where any of
    /// them is.
    #[must_use]
    pub fn secret_if(text: impl Into<String>, secret: bool) -> Self {
        if secret {
            Self::secret(Secret::new(text))
        } else {
            Self::plain(text)
        }
    }

    /// The text followed by the plain `text`.
    #[must_use]
    pub fn and(mut self, text: impl Into<String>) -> Self {
        self.0.push(Segment::Plain(text.into()));
        self
    }

    /// The text followed by `secret`.
    #[must_use]
    pub fn and_secret(mut self, secret: Secret<String>) -> Self {
        self.0.push(Segment::Secret(secret));
        self
    }

    /// The text with every secret's value, for the adapter that sends it.
    ///
    /// The text is zeroed when it is dropped, as each secret in it is. It is
    /// built in a buffer of its whole length, so no shorter copy of it is
    /// left behind by a buffer that grew.
    ///
    /// What it answers is plain text, held to no host: a bound secret in
    /// the text has left its binding where the text is exposed by hand, as
    /// [`Secret::expose`] says.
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

    /// The secrets of the text, in their order.
    pub fn secrets(&self) -> impl Iterator<Item = &Secret<String>> {
        self.0.iter().filter_map(|segment| match segment {
            Segment::Secret(secret) => Some(secret),
            Segment::Plain(_) => None,
        })
    }

    /// The bound secrets of the text, each by its name and its hosts
    /// alone, in their order: what a request keeps of a text it writes out
    /// as bytes, so that the bytes are held to where their secrets may go.
    pub fn carried(&self) -> impl Iterator<Item = Carried> + '_ {
        self.secrets().filter_map(Secret::carried)
    }

    /// Where the whole text may be sent: what every bound secret in it
    /// lets through, [narrowed](Bound::narrowed) to what all of them do.
    /// Nothing where none of its secrets is bound, and the text may go
    /// anywhere.
    ///
    /// It is the binding of a secret made from the whole text, such as a
    /// URL spelled again and held as one secret.
    #[must_use]
    pub fn bound(&self) -> Option<Bound> {
        self.secrets()
            .filter_map(Secret::bound)
            .cloned()
            .reduce(|held, next| held.narrowed(&next))
    }

    /// Whether any piece of the text is a secret, whatever its value.
    ///
    /// It is what a guard asks before a text leaves in clear, and what
    /// decides whether a text made from this one is held as a secret too.
    /// An empty secret is a secret all the same: what it is was the
    /// caller's to say.
    #[must_use]
    pub fn holds_secret(&self) -> bool {
        self.secrets().next().is_some()
    }
}

/// `text` with the value of each of `secrets` replaced by what `stand_in`
/// answers for it, wherever it stands.
///
/// It is for a text that was never held in pieces, such as a client's
/// account of a failure that quotes the URL it failed on, or a recording of
/// what was sent: the secrets known to be in it are found again by their
/// values. The longest is taken out first, counted in bytes, so a secret
/// that holds another is taken out whole, and not left in pieces around the
/// shorter one; of two as long, the one handed over first. A secret whose
/// value is empty stands everywhere and in nothing, and is passed over.
/// What `stand_in` answers is written as it is, as
/// [`SecretText::redacted_with`] writes it.
#[must_use]
pub fn without_secrets<'s, S: AsRef<str>>(
    text: &str,
    secrets: impl IntoIterator<Item = &'s Secret<String>>,
    mut stand_in: impl FnMut(&Secret<String>) -> S,
) -> String {
    let mut secrets: Vec<&Secret<String>> = secrets
        .into_iter()
        .filter(|secret| !secret.expose().is_empty())
        .collect();
    secrets.sort_by_key(|secret| Reverse(secret.expose().len()));
    secrets.into_iter().fold(text.to_owned(), |text, secret| {
        text.replace(secret.expose().as_str(), stand_in(secret).as_ref())
    })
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
