//! The headers of a request or a response.

use std::fmt;

use lunarlight_secret::{Secret, SecretText};

/// The headers received from elsewhere whose values are shown.
///
/// Each says something about the message itself, in a grammar that leaves no
/// room for a credential. Any other header may carry one, whatever it is
/// called: a session rides in `Set-Cookie`, and a webhook's shared token in a
/// header its sender named.
const SHOWN: &[&str] = &[
    "allow",
    "content-encoding",
    "content-length",
    "content-type",
    "date",
    "deprecation",
    "last-modified",
    "retry-after",
    "sunset",
];

/// The headers of a request or a response, in order.
///
/// A list rather than a map, because a header may be sent more than once and
/// folding the copies would make what is read depend on which was folded
/// last. A name is found whatever case it is spelled in: names carry no case
/// on the wire and every service spells them differently, so the matching is
/// done here and not at each caller, where it would hold until one forgets.
///
/// It is a type of its own so that a verifier can take the headers of a
/// request that never was a [`Request`](crate::Request): the ones a web
/// framework received.
///
/// Its `Debug` and its `Display` show each value with its secrets redacted.
#[derive(Clone, PartialEq, Eq, Default)]
pub struct Headers(Vec<(String, SecretText)>);

impl Headers {
    /// No headers.
    #[must_use]
    pub const fn new() -> Self {
        Self(Vec::new())
    }

    /// The headers of a message that came from elsewhere, as a client or a
    /// web framework read them.
    ///
    /// Nobody here knows which of their values are credentials, so each is
    /// held as one unless its header is known to carry none, such as
    /// `Content-Type` and `Date`. What a value is shown as changes nothing
    /// about reading it: [`get`](Self::get) and `expose` answer it whole.
    #[must_use]
    pub fn received<N, V>(headers: impl IntoIterator<Item = (N, V)>) -> Self
    where
        N: Into<String>,
        V: Into<String>,
    {
        Self(
            headers
                .into_iter()
                .map(|(name, value)| one_received(name.into(), value.into()))
                .collect(),
        )
    }

    /// Adds the header `name`, after any it already has of that name.
    ///
    /// The value is a `SecretText` and not whatever becomes one, so a token
    /// cannot be put into a header as plain text without that being written.
    pub fn add(&mut self, name: impl Into<String>, value: SecretText) {
        self.0.push((name.into(), value));
    }

    /// Sets the header `name` to `value` alone, in place of every value it
    /// held.
    pub fn set(&mut self, name: &str, value: SecretText) {
        self.0.retain(|(held, _)| !held.eq_ignore_ascii_case(name));
        self.add(name, value);
    }

    /// The value of the header `name`, or nothing where it was not sent.
    ///
    /// The first, where it was sent more than once. That is the right answer
    /// for a header that has one value, such as a content type: a second one
    /// is a sender contradicting itself, not adding to what it said. For a
    /// header that is a list, or where a second copy is itself a reason to
    /// refuse, there is [`all`](Self::all).
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&SecretText> {
        self.all(name).next()
    }

    /// Every value of the header `name`, in the order they were sent.
    pub fn all<'h>(&'h self, name: &str) -> impl Iterator<Item = &'h SecretText> {
        self.0
            .iter()
            .filter(move |(held, _)| held.eq_ignore_ascii_case(name))
            .map(|(_, value)| value)
    }

    /// Every header, in order, with its name as it was spelled: for the
    /// adapter that sends them.
    pub fn iter(&self) -> std::slice::Iter<'_, (String, SecretText)> {
        self.0.iter()
    }
}

/// One header from elsewhere, its value held as its name allows.
fn one_received(name: String, value: String) -> (String, SecretText) {
    let shown = SHOWN.iter().any(|shown| shown.eq_ignore_ascii_case(&name));
    let value = if shown {
        SecretText::plain(value)
    } else {
        SecretText::secret(Secret::new(value))
    };
    (name, value)
}

impl<'a> IntoIterator for &'a Headers {
    type Item = &'a (String, SecretText);
    type IntoIter = std::slice::Iter<'a, (String, SecretText)>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl fmt::Debug for Headers {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_map()
            .entries(self.iter().map(|(name, value)| (name, value.redacted())))
            .finish()
    }
}

/// A line for each header, as HTTP writes them and with their secrets
/// redacted.
impl fmt::Display for Headers {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.iter().enumerate().try_for_each(|(at, (name, value))| {
            let before = if at == 0 { "" } else { "\n" };
            write!(f, "{before}{name}: {value}")
        })
    }
}

#[cfg(test)]
mod tests;
