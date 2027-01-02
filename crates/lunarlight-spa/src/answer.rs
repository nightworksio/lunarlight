//! What a request is answered with.

use std::borrow::Cow;
use std::fmt;
use std::ops::Range;
use std::sync::Arc;

use crate::content::Coding;

/// The answer to a request for a file or for the page: a status, its headers
/// and the bytes of it.
///
/// The bytes are the app's own and are not copied, and nor are the headers
/// that are the same in each answer, such as the policy of its page: they are
/// written once, as the app is built, and lent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer<'s> {
    status: u16,
    headers: Vec<Header<'s>>,
    /// The security headers of its site, after its own.
    security: &'s [(&'static str, String)],
    body: &'s [u8],
    kept: Kept,
    whole: Option<Whole<'s>>,
}

/// A header of an answer's own: one of its site's, lent, or one written for
/// the request.
pub(crate) type Header<'s> = (&'static str, Cow<'s, str>);

/// The bytes of an answer as its site keeps them, for a host that sends
/// them from there: every answer of a file shares them, and none copies
/// them.
#[derive(Clone, PartialEq, Eq)]
pub enum Kept {
    /// Bytes the program holds for as long as it runs, as `include_bytes!`
    /// gives them.
    Lasting(&'static [u8]),
    /// The bytes of `range` of `bytes`.
    Shared {
        /// Every byte of the form of the file the answer is of.
        bytes: Arc<[u8]>,
        /// Those of them it answers with.
        range: Range<usize>,
    },
}

/// How many bytes it has, and none of them: an app's module is a few
/// million.
impl fmt::Debug for Kept {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let length = match self {
            Self::Lasting(bytes) => bytes.len(),
            Self::Shared { range, .. } => range.len(),
        };
        f.debug_struct("Kept")
            .field("length", &length)
            .finish_non_exhaustive()
    }
}

/// The answer a `304` stands for: the one the client holds.
///
/// A `304` says neither its type nor its coding, so whoever changes an
/// answer on its way out, packing it say, reads here what it would have done
/// to the whole.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct Whole<'s> {
    /// The coding its bytes were packed in beforehand, where they were.
    pub coding: Option<Coding>,
    /// Its media type.
    pub media: &'s str,
    /// How many bytes it has, as it is packed.
    pub length: usize,
}

impl<'s> Answer<'s> {
    /// The answer of `status` with `headers` and no body.
    pub(crate) const fn new(status: u16, headers: Vec<Header<'s>>) -> Self {
        Self {
            status,
            headers,
            security: &[],
            body: &[],
            kept: Kept::Lasting(&[]),
            whole: None,
        }
    }

    /// The same, with `body`, which its site keeps as `kept`.
    pub(crate) fn with_body(mut self, body: &'s [u8], kept: Kept) -> Self {
        self.body = body;
        self.kept = kept;
        self
    }

    /// The same, a `304`, standing for `whole`.
    pub(crate) const fn standing_for(mut self, whole: Whole<'s>) -> Self {
        self.whole = Some(whole);
        self
    }

    /// The same, with the security headers `security` after its own.
    pub(crate) const fn with(mut self, security: &'s [(&'static str, String)]) -> Self {
        self.security = security;
        self
    }

    /// Its status.
    #[must_use]
    pub const fn status(&self) -> u16 {
        self.status
    }

    /// Its headers, each name in lower case and once: its own, and then its
    /// site's [`security_headers`](crate::Site::security_headers).
    pub fn headers(&self) -> impl Iterator<Item = (&'static str, &str)> {
        let own = self.headers.iter().map(|(name, value)| (*name, &**value));
        let security = self.security.iter();
        own.chain(security.map(|(name, value)| (*name, value.as_str())))
    }

    /// The value of its header `name`, in lower case, where it has one.
    #[must_use]
    pub fn header(&self, name: &str) -> Option<&str> {
        let header = self.headers().find(|(named, _)| *named == name);
        header.map(|(_, value)| value)
    }

    /// Its bytes: none to a `HEAD`, whose `content-length` says how many a
    /// `GET` is given.
    #[must_use]
    pub const fn body(&self) -> &'s [u8] {
        self.body
    }

    /// Its bytes as its site keeps them, which a host sends from there and
    /// copies for no request.
    #[must_use]
    pub fn kept(&self) -> Kept {
        self.kept.clone()
    }

    /// What it stands for where it is a `304`; nothing for any other, which
    /// says it in its own headers.
    #[must_use]
    pub const fn whole(&self) -> Option<Whole<'s>> {
        self.whole
    }
}
