//! What a request is answered with.

use crate::content::Coding;

/// The answer to a request for a file or for the page: a status, its headers
/// and the bytes of it, which are the app's own and are not copied.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer<'s> {
    status: u16,
    headers: Vec<(&'static str, String)>,
    body: &'s [u8],
    whole: Option<Whole<'s>>,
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
    /// The answer of `status` with `headers` and `body`.
    pub(crate) const fn new(
        status: u16,
        headers: Vec<(&'static str, String)>,
        body: &'s [u8],
    ) -> Self {
        Self {
            status,
            headers,
            body,
            whole: None,
        }
    }

    /// The same, a `304`, standing for `whole`.
    pub(crate) const fn standing_for(mut self, whole: Whole<'s>) -> Self {
        self.whole = Some(whole);
        self
    }

    /// The same, with `headers` after its own.
    pub(crate) fn with(mut self, headers: &[(&'static str, String)]) -> Self {
        self.headers.extend(headers.iter().cloned());
        self
    }

    /// Its status.
    #[must_use]
    pub const fn status(&self) -> u16 {
        self.status
    }

    /// Its headers, each name in lower case and once.
    #[must_use]
    pub fn headers(&self) -> &[(&'static str, String)] {
        &self.headers
    }

    /// The value of its header `name`, in lower case, where it has one.
    #[must_use]
    pub fn header(&self, name: &str) -> Option<&str> {
        let header = self.headers.iter().find(|(named, _)| *named == name);
        header.map(|(_, value)| value.as_str())
    }

    /// Its bytes: none to a `HEAD`, whose `content-length` says how many a
    /// `GET` is given.
    #[must_use]
    pub const fn body(&self) -> &'s [u8] {
        self.body
    }

    /// What it stands for where it is a `304`; nothing for any other, which
    /// says it in its own headers.
    #[must_use]
    pub const fn whole(&self) -> Option<Whole<'s>> {
        self.whole
    }
}
