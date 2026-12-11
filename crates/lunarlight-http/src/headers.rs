//! The headers of a request or a response.

use std::fmt;

use lunarlight_secret::{Secret, SecretText};

use crate::field::tchar;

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
/// A header given to it is held only where it can be written as one
/// header: a name that is a token of RFC 9110, and a value with no
/// carriage return, line feed or NUL in it. A client that writes either as
/// it is would end the header there and read the rest, which may be what a
/// caller was sent, as a header of its own or as a request of its own, and
/// whether a client refuses one is its own check. So a header that cannot
/// be written is not held, the headers keep why, and a client sends no
/// headers that [`unsendable`](Self::unsendable) answers for. The headers
/// of a message that came from elsewhere are held as they arrived, for a
/// verifier, and are refused the same way if they are sent.
///
/// Its `Debug` and its `Display` show each value with its secrets redacted.
#[derive(Clone, PartialEq, Eq, Default)]
pub struct Headers {
    /// Each name and value, in order.
    held: Vec<(String, SecretText)>,
    /// Why the first header given that could not be written was not held.
    refused: Option<HeaderError>,
}

impl Headers {
    /// No headers.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            held: Vec::new(),
            refused: None,
        }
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
        Self {
            held: headers
                .into_iter()
                .map(|(name, value)| one_received(name.into(), value.into()))
                .collect(),
            refused: None,
        }
    }

    /// Adds the header `name`, after any it already has of that name, where
    /// it can be written as one header; where it cannot, it is not held and
    /// [`unsendable`](Self::unsendable) answers why.
    ///
    /// The value is a `SecretText` and not whatever becomes one, so a token
    /// cannot be put into a header as plain text without that being written.
    pub fn add(&mut self, name: impl Into<String>, value: SecretText) {
        let name = name.into();
        match unwritable(&name, &value.expose()) {
            None => self.held.push((name, value)),
            Some(fault) => self.refused = self.refused.or(Some(fault)),
        }
    }

    /// Sets the header `name` to `value` alone, in place of every value it
    /// held, and [`add`](Self::add)s it as that does.
    pub fn set(&mut self, name: &str, value: SecretText) {
        self.held
            .retain(|(held, _)| !held.eq_ignore_ascii_case(name));
        self.add(name, value);
    }

    /// Why these headers cannot be sent, or nothing where they can: the
    /// first header given that could not be written as one header, and
    /// otherwise the first held that cannot, as one received may be.
    ///
    /// A client refuses to send a request this answers for, and says so
    /// with the reason this gives, which names neither the header nor its
    /// value: the value may be a credential, and the name be made of one.
    #[must_use]
    pub fn unsendable(&self) -> Option<HeaderError> {
        self.refused.or_else(|| {
            self.held
                .iter()
                .find_map(|(name, value)| unwritable(name, &value.expose()))
        })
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
        self.held
            .iter()
            .filter(move |(held, _)| held.eq_ignore_ascii_case(name))
            .map(|(_, value)| value)
    }

    /// Every header, in order, with its name as it was spelled: for the
    /// adapter that sends them.
    pub fn iter(&self) -> std::slice::Iter<'_, (String, SecretText)> {
        self.held.iter()
    }
}

/// Why the header `name: value` cannot be written as one header, or nothing
/// where it can: a name that is no token of RFC 9110 (section 5.6.2), or a
/// value that holds a carriage return, a line feed or a NUL, each of which
/// a client may read as the end of the header. The name is read first.
fn unwritable(name: &str, value: &str) -> Option<HeaderError> {
    if name.is_empty() {
        return Some(HeaderError::new(HeaderKind::Name, 0));
    }
    if let Some(at) = name.bytes().position(|byte| !tchar(char::from(byte))) {
        return Some(HeaderError::new(HeaderKind::Name, at));
    }
    value
        .bytes()
        .position(|byte| matches!(byte, b'\r' | b'\n' | b'\0'))
        .map(|at| HeaderError::new(HeaderKind::Value, at))
}

/// What makes a header one that cannot be written as one header.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum HeaderKind {
    /// Its name is no token of RFC 9110: empty, or holding a byte that is
    /// not a letter, a digit or one of ``!#$%&'*+-.^_`|~``.
    Name,
    /// Its value holds a carriage return, a line feed or a NUL.
    Value,
}

impl HeaderKind {
    /// The kind's name, in `snake_case`: the same in every language.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Name => "name",
            Self::Value => "value",
        }
    }
}

impl fmt::Display for HeaderKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Name => "a header's name is a token of RFC 9110",
            Self::Value => "a header's value holds no carriage return, line feed or NUL",
        })
    }
}

/// Why a header cannot be written as one header, and the byte of its name
/// or its value the fault is at. It holds neither.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct HeaderError {
    kind: HeaderKind,
    at: usize,
}

impl HeaderError {
    /// The error of `kind` at the byte `at`.
    const fn new(kind: HeaderKind, at: usize) -> Self {
        Self { kind, at }
    }

    /// What is wrong.
    #[must_use]
    pub const fn reason(&self) -> HeaderKind {
        self.kind
    }

    /// The kind's name, as [`HeaderKind::name`] gives it.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.kind.name()
    }

    /// The byte the fault is at, the first being 0: of the name for a
    /// [`HeaderKind::Name`], 0 where it is empty, and of the value for a
    /// [`HeaderKind::Value`].
    #[must_use]
    pub const fn at(&self) -> usize {
        self.at
    }
}

impl fmt::Display for HeaderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}, at byte {}", self.kind, self.at)
    }
}

impl std::error::Error for HeaderError {}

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
