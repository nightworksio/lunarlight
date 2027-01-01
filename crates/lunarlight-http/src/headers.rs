//! The headers of a request or a response.

use std::fmt;

use lunarlight_secret::{SecretText, Segment};

use crate::field::{outside, tchar};
use crate::shown::ShownHeaders;
use crate::withheld::shown_each;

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
/// header, as [`unwritable`](Self::unwritable) says: a name that is a token
/// of RFC 9110, and a value that is a field-value of it. A client that
/// writes a line end as it is would end the header there and read the
/// rest, which may be what a caller was sent, as a header of its own or as
/// a request of its own; and the clients part on the rest of what a
/// field-value refuses, one refusing a control byte that another sends, or
/// trimming a space at an end that another keeps, so the same request
/// would go out as different bytes. So a header that cannot be written is
/// not held, the headers keep why, and a client sends no headers that
/// [`unsendable`](Self::unsendable) answers for. A refusal stays where a
/// header is [`set`](Self::set) in place of the refused one, as it does in
/// the languages that refuse such a header where it is given, before
/// anything can be set after it: a request is refused alike in each.
/// The headers of a message that came from elsewhere are held as they
/// arrived, for a verifier, and are refused the same way if they are sent.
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
    /// held as one unless its header is one of the
    /// [standard](ShownHeaders::STANDARD) ones that are shown, such as
    /// `Content-Type` and `Date`, and its value reads as no credential. What
    /// a value is shown as changes nothing about reading it:
    /// [`get`](Self::get) and `expose` answer it whole.
    #[must_use]
    pub fn received<N, V>(headers: impl IntoIterator<Item = (N, V)>) -> Self
    where
        N: Into<String>,
        V: Into<String>,
    {
        Self::received_showing(headers, &ShownHeaders::STANDARD)
    }

    /// As [`received`](Self::received), the headers that are shown being
    /// those of `shown`.
    #[must_use]
    pub fn received_showing<N, V>(
        headers: impl IntoIterator<Item = (N, V)>,
        shown: &ShownHeaders,
    ) -> Self
    where
        N: Into<String>,
        V: Into<String>,
    {
        let held = headers.into_iter().map(|(name, value)| {
            let name = name.into();
            let value = shown.hold(&name, value.into());
            (name, value)
        });
        Self {
            held: held.collect(),
            refused: None,
        }
    }

    /// The headers of a message that came from elsewhere, each value as
    /// the bytes it arrived as, held as [`received`](Self::received) holds
    /// them: each byte read as the character of its own number.
    ///
    /// That is how WHATWG's Fetch standard reads a header's value (its
    /// "isomorphic decode"), and so how a script on `fetch` reads one. A
    /// value past ASCII, which RFC 9110 §5.5 lets a message carry as
    /// opaque bytes, is read the same by every client that hands its bytes
    /// here, whatever they are: bytes that are no UTF-8 are not replaced,
    /// and bytes that are UTF-8 are not taken for it, so a header is never
    /// read as one thing by one client and another by the next, and is
    /// written back as the bytes it arrived as. A header whose own grammar
    /// says its value is UTF-8 is decoded by its reader from these
    /// characters' numbers.
    ///
    /// ```
    /// use lunarlight_http::Headers;
    ///
    /// let headers = Headers::received_bytes([
    ///     ("X-Note", &b"caf\xe9"[..]),
    ///     ("X-Said", "caf\u{e9}".as_bytes()),
    /// ]);
    /// let read = |name| headers.get(name).map(|value| value.expose().to_string());
    /// assert_eq!(read("x-note").as_deref(), Some("caf\u{e9}"));
    /// assert_eq!(read("x-said").as_deref(), Some("caf\u{c3}\u{a9}"));
    /// ```
    #[must_use]
    pub fn received_bytes<N, B>(headers: impl IntoIterator<Item = (N, B)>) -> Self
    where
        N: Into<String>,
        B: AsRef<[u8]>,
    {
        Self::received_bytes_showing(headers, &ShownHeaders::STANDARD)
    }

    /// As [`received_bytes`](Self::received_bytes), the headers that are
    /// shown being those of `shown`.
    #[must_use]
    pub fn received_bytes_showing<N, B>(
        headers: impl IntoIterator<Item = (N, B)>,
        shown: &ShownHeaders,
    ) -> Self
    where
        N: Into<String>,
        B: AsRef<[u8]>,
    {
        let headers = headers.into_iter();
        let headers = headers.map(|(name, value)| (name, isomorphic(value.as_ref())));
        Self::received_showing(headers, shown)
    }

    /// Adds the header `name`, after any it already has of that name, where
    /// it can be written as one header; where it cannot, it is not held and
    /// [`unsendable`](Self::unsendable) answers why.
    ///
    /// The value is a `SecretText` and not whatever becomes one, so a token
    /// cannot be put into a header as plain text without that being written.
    pub fn add(&mut self, name: impl Into<String>, value: SecretText) {
        let name = name.into();
        match Self::unwritable_text(&name, &value) {
            None => self.held.push((name, value)),
            Some(fault) => {
                self.refused.get_or_insert(fault);
            }
        }
    }

    /// Sets the header `name` to `value` alone, in place of every value it
    /// held, and [`add`](Self::add)s it as that does.
    ///
    /// A header of that name that was refused stays refused: a caller that
    /// gave a value that cannot be written has a fault to mend where it
    /// gave it, and a request whose `Accept` was refused is not made
    /// sendable by the `Accept` a later step sets.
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
    /// Where the fault is in a secret that has a name, it names the secret,
    /// as [`HeaderError::secret`] says, so whoever reads the refusal knows
    /// which credential to mend.
    #[must_use]
    pub fn unsendable(&self) -> Option<HeaderError> {
        self.refused.clone().or_else(|| {
            self.held
                .iter()
                .find_map(|(name, value)| Self::unwritable_text(name, value))
        })
    }

    /// Why the header `name: value` cannot be written, as
    /// [`unwritable`](Self::unwritable) says, with the name of the secret of
    /// `value` the fault is in, where it is in one that has a name.
    fn unwritable_text(name: &str, value: &SecretText) -> Option<HeaderError> {
        Self::unwritable(name, &value.expose()).map(|fault| fault.in_value(value))
    }

    /// Why the header `name: value` cannot be written as one header, or
    /// nothing where it can: the rule every header given to headers is
    /// held to, for whatever else writes one.
    ///
    /// The name is a token of RFC 9110 (section 5.6.2). The value is a
    /// field-value of it (section 5.5) in ASCII: no control byte but a
    /// tab, no space or tab at either end, and no byte past ASCII. A
    /// carriage return, a line feed or a NUL may end the header in a client
    /// that writes it as it is; another control byte is refused by one
    /// client and sent by another; a space at an end is trimmed by one and
    /// kept by another; and a character past ASCII is sent as its UTF-8 by
    /// one, as one byte of Latin-1 by another, and refused by a third. So a
    /// value past ASCII is encoded first, as the header's own grammar says
    /// it is, by whoever writes it. The name is read first, and the fault
    /// is at the first byte that breaks the rule.
    ///
    /// ```
    /// use lunarlight_http::{HeaderKind, Headers};
    ///
    /// assert_eq!(Headers::unwritable("Accept", "text/html"), None);
    /// assert_eq!(Headers::unwritable("Accept", "a\tb"), None);
    /// let fault = Headers::unwritable("Accept", "text/html ").unwrap();
    /// assert_eq!((fault.reason(), fault.at()), (HeaderKind::Value, 9));
    /// let fault = Headers::unwritable("User-Agent", "caf\u{e9}").unwrap();
    /// assert_eq!((fault.reason(), fault.at()), (HeaderKind::Value, 3));
    /// let fault = Headers::unwritable("X Y", "a\n").unwrap();
    /// assert_eq!((fault.reason(), fault.at()), (HeaderKind::Name, 1));
    /// ```
    #[must_use]
    pub fn unwritable(name: &str, value: &str) -> Option<HeaderError> {
        header_fault(name, value, |byte| byte.is_ascii_graphic())
    }

    /// Why `name: value` is no header of RFC 9110 at all, or nothing where
    /// it is one: the rule of [`unwritable`](Self::unwritable) without its
    /// bound to ASCII, for whatever reads a header that was received, as a
    /// recording of a response is read.
    ///
    /// A byte past ASCII is obs-text, which RFC 9110 lets a message carry
    /// and its recipient keep, so a server may answer one and a recording
    /// of its answer hold it; no client here sends one. The name is read
    /// first, and the fault is at the first byte that breaks the rule.
    ///
    /// ```
    /// use lunarlight_http::Headers;
    ///
    /// assert_eq!(Headers::malformed("X-Note", "caf\u{e9}"), None);
    /// assert!(Headers::malformed("X-Note", "caf\u{e9} ").is_some());
    /// assert!(Headers::unwritable("X-Note", "caf\u{e9}").is_some());
    /// ```
    #[must_use]
    pub fn malformed(name: &str, value: &str) -> Option<HeaderError> {
        header_fault(name, value, |byte| {
            byte.is_ascii_graphic() || !byte.is_ascii()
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

    /// The first header given that could not be written as one header,
    /// and so was not held, where one was.
    #[cfg(feature = "http")]
    pub(crate) const fn refused(&self) -> Option<&HeaderError> {
        self.refused.as_ref()
    }

    /// These headers but each whose name `dropped` answers for, in order,
    /// a refusal kept as it was: what a proxy passes on.
    pub(crate) fn without(&self, dropped: impl Fn(&str) -> bool) -> Self {
        Self {
            held: self
                .held
                .iter()
                .filter(|(name, _)| !dropped(name.as_str()))
                .cloned()
                .collect(),
            refused: self.refused.clone(),
        }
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

/// The first fault of the header `name: value`: a name that is no token,
/// or a value with a byte that is neither one `anywhere` takes nor a space
/// or a tab away from either end.
fn header_fault(name: &str, value: &str, anywhere: impl Fn(u8) -> bool) -> Option<HeaderError> {
    if name.is_empty() {
        return Some(HeaderError::new(HeaderKind::Name, 0));
    }
    if let Some(at) = name.bytes().position(|byte| !tchar(char::from(byte))) {
        return Some(HeaderError::new(HeaderKind::Name, at));
    }
    outside(value, anywhere, |byte| matches!(byte, b' ' | b'\t'))
        .map(|at| HeaderError::new(HeaderKind::Value, at))
}

/// What makes a header one that cannot be written as one header.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum HeaderKind {
    /// Its name is no token of RFC 9110: empty, or holding a byte that is
    /// not a letter, a digit or one of ``!#$%&'*+-.^_`|~``.
    Name,
    /// Its value is no field-value of RFC 9110 in ASCII: it holds a control
    /// byte other than a tab, a space or a tab at either end, or a byte past
    /// ASCII.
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
            Self::Value => {
                "a header's value is ASCII, with no control byte but a tab and no white space at either end"
            }
        })
    }
}

/// Why a header cannot be written as one header, the byte of its name or
/// its value the fault is at, and the name of the secret the fault is in,
/// where it is in one that has a name. It holds neither the header's name
/// nor its value.
///
/// A secret's name is no secret: it is what the secret is shown as wherever
/// it would be, and it is what tells whoever reads the refusal which
/// credential to mend, a token read from a file with its line end kept, say.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct HeaderError {
    kind: HeaderKind,
    at: usize,
    secret_name: Option<String>,
}

impl HeaderError {
    /// The error of `kind` at the byte `at`, in no secret.
    pub(crate) const fn new(kind: HeaderKind, at: usize) -> Self {
        Self {
            kind,
            at,
            secret_name: None,
        }
    }

    /// The same error, of a value that is `value`, naming the secret of it
    /// the fault is in, where it is in one that has a name. A fault of a
    /// header's name is in no secret.
    pub(crate) fn in_value(mut self, value: &SecretText) -> Self {
        if self.kind == HeaderKind::Value {
            self.secret_name = secret_at(value, self.at).map(str::to_owned);
        }
        self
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

    /// The name of the secret the fault is in, where the value was given as
    /// a [`SecretText`] and the byte the fault is at is one of a secret that
    /// has a name. Nothing where the fault is in plain text, in a secret with
    /// no name, or in a header's name, and nothing from
    /// [`Headers::unwritable`], which is given the value as text.
    #[must_use]
    pub fn secret(&self) -> Option<&str> {
        self.secret_name.as_deref()
    }
}

/// The name of the secret of `value` whose bytes hold the byte `at`, where
/// that secret has one.
fn secret_at(value: &SecretText, at: usize) -> Option<&str> {
    let mut end = 0_usize;
    let holding = value.segments().iter().find(|segment| {
        let length = match segment {
            Segment::Plain(text) => text.len(),
            Segment::Secret(secret) => secret.expose().len(),
        };
        end = end.saturating_add(length);
        at < end
    });
    match holding {
        Some(Segment::Secret(secret)) => secret.name(),
        _ => None,
    }
}

impl fmt::Display for HeaderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}, at byte {}", self.kind, self.at)?;
        match &self.secret_name {
            Some(name) => write!(f, ", in the secret {name}"),
            None => Ok(()),
        }
    }
}

impl std::error::Error for HeaderError {}

/// `bytes` as text, each the character of its own number: what WHATWG's
/// Fetch standard calls an isomorphic decode, which is how a header's value
/// is read here, so it is written back as the bytes it was read as.
///
/// A host whose runtime holds a header's value, or any bytes it keeps, as
/// text writes them so, and reads each character back as the byte of its
/// number.
///
/// ```
/// assert_eq!(lunarlight_http::isomorphic(b"caf\xe9"), "caf\u{e9}");
/// ```
#[must_use]
pub fn isomorphic(bytes: &[u8]) -> String {
    bytes.iter().copied().map(char::from).collect()
}

/// The bytes `text` holds a character for each of, each the byte of its
/// character's number: what WHATWG's Fetch standard calls an isomorphic
/// encode, the inverse of [`isomorphic`], and how a header's value that a
/// runtime holds as text is written as the bytes it arrived as.
///
/// ```
/// assert_eq!(lunarlight_http::isomorphic_bytes("caf\u{e9}"), Ok(b"caf\xe9".to_vec()));
/// assert_eq!(lunarlight_http::isomorphic_bytes("caf\u{e9}\u{2603}"), Err(5));
/// ```
///
/// # Errors
///
/// The byte at which `text` holds its first character past what a byte
/// holds, as no text [`isomorphic`] wrote does.
pub fn isomorphic_bytes(text: &str) -> Result<Vec<u8>, usize> {
    text.char_indices()
        .map(|(at, c)| u8::try_from(u32::from(c)).map_err(|_| at))
        .collect()
}

impl<'a> IntoIterator for &'a Headers {
    type Item = &'a (String, SecretText);
    type IntoIter = std::slice::Iter<'a, (String, SecretText)>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

/// Each header by its name, a credential in its value withheld as
/// [`withheld`](crate::withheld) says, however it was given.
impl fmt::Debug for Headers {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_map().entries(shown_each(self.iter())).finish()
    }
}

/// A line for each header, as HTTP writes them and with a credential in its
/// value withheld, as `Debug` withholds it.
impl fmt::Display for Headers {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        shown_each(self.iter())
            .enumerate()
            .try_for_each(|(at, (name, value))| {
                let before = if at == 0 { "" } else { "\n" };
                write!(f, "{before}{name}: {value}")
            })
    }
}

#[cfg(test)]
mod tests;
