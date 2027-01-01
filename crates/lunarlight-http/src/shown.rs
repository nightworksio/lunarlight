//! Which headers received from elsewhere are shown, and what of their
//! values is.

use std::borrow::Cow;
use std::fmt;

use lunarlight_secret::{Secret, SecretText};
use lunarlight_withheld::withheld;

use crate::field::is_token;
use crate::withheld::{opens_with_a_scheme, reads_as_key, withholds};

/// The names of a set, in lower case: the standard ones are borrowed, so
/// that the set a message is received by where nobody set one costs nothing.
type Names = Cow<'static, [Cow<'static, str>]>;

/// The names of [`ShownHeaders::STANDARD`].
const STANDARD: &[Cow<'static, str>] = &[
    Cow::Borrowed("accept"),
    Cow::Borrowed("accept-encoding"),
    Cow::Borrowed("accept-language"),
    Cow::Borrowed("allow"),
    Cow::Borrowed("content-encoding"),
    Cow::Borrowed("content-length"),
    Cow::Borrowed("content-type"),
    Cow::Borrowed("date"),
    Cow::Borrowed("deprecation"),
    Cow::Borrowed("last-modified"),
    Cow::Borrowed("retry-after"),
    Cow::Borrowed("sunset"),
];

/// The headers received from elsewhere whose values are shown where the
/// message is printed.
///
/// Nobody here knows what a sender put into a header, so a received value
/// is held as a secret, and is shown redacted, unless its header is one of
/// these. The [standard](Self::STANDARD) ones say something about the
/// message itself, such as `Content-Type` and `Date`, or which format and
/// language its sender asks for: `Accept`, `Accept-Encoding` and
/// `Accept-Language`. An application adds a header of its own with
/// [`with`](Self::with), takes one away with [`without`](Self::without), or
/// begins with [`NONE`](Self::NONE). A name is read in any case.
///
/// A name is no promise of what is in the value: a sender may put any text
/// into an `Accept`. So two things no set loosens:
///
/// - A value that reads as a credential is held as a secret under any name:
///   one that opens with a scheme such as `Bearer`, one that holds a token,
///   a URL with a login or a query, or a setting such as `api_key=`, and of
///   any other value each word that is a key. The `boundary` a browser
///   draws for a form is such a word, and the rest of its `Content-Type` is
///   shown.
/// - A header that carries a credential by its name, as
///   [`withheld::withholds`](crate::withheld::withholds) tells one, is
///   refused when it is added.
///
/// The set is handed over where a message is received, by
/// [`Headers::received_showing`](crate::Headers::received_showing), and
/// nothing asks for one where a message is printed.
///
/// ```
/// use lunarlight_http::{Headers, ShownHeaders};
///
/// let shown = ShownHeaders::STANDARD.with("X-Served-By")?.without("Date")?;
/// let headers = Headers::received_showing(
///     [("X-Served-By", "edge-3"), ("Date", "Fri, 01 Jan 2027 00:00:00 GMT")],
///     &shown,
/// );
/// assert_eq!(headers.to_string(), "X-Served-By: edge-3\nDate: [REDACTED]");
/// assert_eq!(shown.with("Set-Cookie").unwrap_err().kind(), "credential");
/// # Ok::<(), lunarlight_http::ShownHeadersError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShownHeaders(Names);

impl ShownHeaders {
    /// The headers shown where nobody says which: what a message says of
    /// itself, and which format and language its sender asks for.
    pub const STANDARD: Self = Self(Cow::Borrowed(STANDARD));

    /// No header at all: every received value is redacted.
    pub const NONE: Self = Self(Cow::Borrowed(&[]));

    /// The same, and the header `name`.
    ///
    /// # Errors
    ///
    /// [`ShownHeadersError::Name`] where `name` is no token of RFC 9110, and
    /// [`ShownHeadersError::Credential`] where a header of that name carries
    /// a credential.
    pub fn with(self, name: &str) -> Result<Self, ShownHeadersError> {
        let lowered = read(name)?;
        // As it was given: a capital cuts a name into its words.
        if withholds(name) {
            return Err(ShownHeadersError::Credential);
        }
        let Self(mut names) = self;
        if !names.iter().any(|shown| *shown == lowered) {
            names.to_mut().push(Cow::Owned(lowered));
        }
        Ok(Self(names))
    }

    /// The same, but the header `name`, where it was among them.
    ///
    /// # Errors
    ///
    /// [`ShownHeadersError::Name`] where `name` is no token of RFC 9110: no
    /// header is called so, and the one that was meant would still be shown.
    pub fn without(self, name: &str) -> Result<Self, ShownHeadersError> {
        let name = read(name)?;
        let Self(mut names) = self;
        names.to_mut().retain(|shown| *shown != name);
        Ok(Self(names))
    }

    /// Whether the header `name` is one of them, in any case.
    #[must_use]
    pub fn shows(&self, name: &str) -> bool {
        self.0.iter().any(|shown| shown.eq_ignore_ascii_case(name))
    }

    /// Their names, in lower case: the standard ones in the order of the
    /// alphabet, and each that was added after them.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.0.iter().map(AsRef::as_ref)
    }

    /// The value `value` of the received header `name`, held so that what
    /// shows it shows no more than these let it.
    pub(crate) fn hold(&self, name: &str, value: String) -> SecretText {
        // One added in small letters may be received with capitals that say
        // that it carries a credential.
        if self.shows(name) && !withholds(name) {
            held(value)
        } else {
            SecretText::secret(Secret::new(value))
        }
    }
}

impl Default for ShownHeaders {
    fn default() -> Self {
        Self::STANDARD
    }
}

/// `name`, a token of RFC 9110, in lower case.
fn read(name: &str) -> Result<String, ShownHeadersError> {
    if is_token(name) {
        Ok(name.to_ascii_lowercase())
    } else {
        Err(ShownHeadersError::Name)
    }
}

/// `value`, of a header that is shown: a secret where it reads as a
/// credential or holds one, and otherwise plain, but for each word of it that
/// is a key.
fn held(value: String) -> SecretText {
    if opens_with_a_scheme(&value) || withheld(&value) != value {
        return SecretText::secret(Secret::new(value));
    }
    let words = || {
        value
            .split_inclusive(parts)
            .map(|word| (word, word.trim_end_matches(parts)))
    };
    if !words().any(|(_, key)| reads_as_key(key)) {
        return SecretText::plain(value);
    }
    words().fold(SecretText::default(), |held, (word, key)| {
        if reads_as_key(key) {
            let end = word.strip_prefix(key).unwrap_or_default();
            held.and_secret(Secret::new(key)).and(end)
        } else {
            held.and(word)
        }
    })
}

/// Whether `character` parts the words of a header's value, as the grammars
/// of HTTP write it between two parts of one. A key in base64 may hold a `/`
/// or a `=` of its own, and each run between them is judged alone.
const fn parts(character: char) -> bool {
    matches!(
        character,
        ' ' | '\t' | ',' | ';' | '=' | '/' | '"' | '(' | ')' | '<' | '>' | '@' | '?' | '#'
    )
}

/// Why a header is not added to [`ShownHeaders`], or taken from them. It
/// says nothing of the name, which may be a value given by mistake.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ShownHeadersError {
    /// The name is no token of RFC 9110, so no header is called so.
    Name,
    /// A header of this name carries a credential, which is shown nowhere.
    Credential,
}

impl ShownHeadersError {
    /// The error's kind, in `snake_case`: what a caller matches on,
    /// whatever the message is worded as, and what a vector expects.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::Name => "name",
            Self::Credential => "credential",
        }
    }
}

impl fmt::Display for ShownHeadersError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Name => "a header that is shown is named by a token of RFC 9110",
            Self::Credential => "a header that carries a credential by its name is never shown",
        })
    }
}

impl std::error::Error for ShownHeadersError {}

#[cfg(test)]
mod tests;
