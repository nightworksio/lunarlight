//! A call to a JSON API: a request that sends JSON and asks for it, and the
//! body of an answer read as the JSON it should be, or why it is not.
//!
//! Every client of a JSON API writes these two the same way, and the part
//! each gets wrong is the failure: a service that refuses says why in its
//! body, and its words are what a person needs to see, but a service that
//! repeats the token it was handed repeats it there too. So a failure
//! quotes an excerpt of the body, withheld as another system's words are,
//! and no more of it.
//!
//! Reading the JSON is the caller's: this crate parses none, so the bytes
//! go to whichever reader the caller uses.

use std::fmt;

use lunarlight_secret::SecretText;
use lunarlight_secret::withheld::Quoted;

use crate::capped::TooLong;
use crate::media::{JSON, MediaReading, MediaType};
use crate::request::Request;
use crate::response::Response;

/// The most characters of a refusal's body that its error quotes. A
/// service's reason is a sentence or two; a page of HTML is not one.
pub const MOST_SAID: usize = 300;

/// The most bytes of a refusal's body that are read as UTF-8 to make its
/// excerpt, which reads ahead of its cut as [`Quoted::excerpt`] does: a
/// long body costs nothing.
const MOST_READ: usize = 4096;

impl Request {
    /// The request sending `body`, which is JSON, as its body, saying so by
    /// its `Content-Type`, and asking for JSON back by its `Accept`; each in
    /// place of any it carried.
    #[must_use]
    pub fn json(self, body: impl Into<Vec<u8>>) -> Self {
        self.replacing("Content-Type", SecretText::plain(JSON))
            .replacing("Accept", SecretText::plain(JSON))
            .body(body)
    }
}

impl Response {
    /// The body of an answer to a JSON call, for the caller's own JSON
    /// reader.
    ///
    /// # Errors
    ///
    /// [`CallError`] of [`CallKind::Status`] where the status is no
    /// success, quoting at most [`MOST_SAID`] characters of the body,
    /// withheld; of [`CallKind::TooLong`] where the body was longer than
    /// the [`most`](Response::most) bytes of it that were read, which it
    /// names; and of [`CallKind::NotJson`] where the answer's
    /// `Content-Type`, read as `reading` says, names a media type that is
    /// not JSON, or none that can be read. An answer that names no type is
    /// read as JSON: many services leave it out.
    pub fn json_body(&self, reading: MediaReading) -> Result<&[u8], CallError> {
        if !self.succeeded() {
            return Err(CallError {
                kind: CallKind::Status,
                status: self.status,
                said: self.body.as_deref().map(excerpt),
                long: None,
            });
        }
        let refused = |kind, long| CallError {
            kind,
            status: self.status,
            said: None,
            long,
        };
        if let Some(named) = self.headers.get("content-type") {
            let json =
                MediaType::read(&named.expose(), reading).is_some_and(|media| media.is_json());
            if !json {
                return Err(refused(CallKind::NotJson, None));
            }
        }
        self.body
            .as_deref()
            .ok_or_else(|| refused(CallKind::TooLong, Some(TooLong::new(self.most))))
    }
}

/// At most [`MOST_SAID`] characters of `body`, read as UTF-8 with what is
/// not replaced, and withheld before it is cut, so that a credential the
/// excerpt holds part of is withheld whole.
fn excerpt(body: &[u8]) -> Quoted {
    let read = body.get(..MOST_READ).unwrap_or(body);
    Quoted::excerpt(&String::from_utf8_lossy(read), MOST_SAID)
}

/// Why the answer to a JSON call is not the JSON it should be.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CallKind {
    /// The status is no success.
    Status,
    /// The body was longer than the most bytes of it that were read.
    TooLong,
    /// The answer names a media type that is not JSON.
    NotJson,
}

impl CallKind {
    /// The kind's name, in `snake_case`: the same in every language.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Status => "status",
            Self::TooLong => "too_long",
            Self::NotJson => "not_json",
        }
    }
}

/// The answer to a JSON call is not the JSON it should be: why, the status
/// it came with, for a refusal what the service said, withheld, and for an
/// answer too long the most bytes of it that were read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallError {
    kind: CallKind,
    status: u16,
    said: Option<Quoted>,
    /// The limit a body too long was read within, as the answer's
    /// [`Response::most`] names it; nothing for another kind.
    long: Option<TooLong>,
}

impl CallError {
    /// Why.
    #[must_use]
    pub const fn reason(&self) -> CallKind {
        self.kind
    }

    /// The kind's name, as [`CallKind::name`] gives it.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.kind.name()
    }

    /// The status the answer came with.
    #[must_use]
    pub const fn status(&self) -> u16 {
        self.status
    }

    /// What a refusal's body says, at most [`MOST_SAID`] characters of it
    /// with every credential withheld; nothing for another kind, or a
    /// refusal whose body was longer than the request reads.
    #[must_use]
    pub const fn said(&self) -> Option<&Quoted> {
        self.said.as_ref()
    }

    /// The most bytes of the body that were read, as the answer's
    /// [`Response::most`] names them, for [`CallKind::TooLong`]: the limit
    /// that held, which may be less than the request asked for. Nothing
    /// for another kind, or where the answer was read within no limit.
    #[must_use]
    pub const fn most(&self) -> Option<usize> {
        match self.long {
            Some(long) => long.most(),
            None => None,
        }
    }

    /// The body too long, and the limit it names, for
    /// [`CallKind::TooLong`]; nothing for another kind.
    #[must_use]
    pub const fn too_long(&self) -> Option<TooLong> {
        self.long
    }
}

impl fmt::Display for CallError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match (self.kind, &self.said) {
            (CallKind::Status, Some(said)) => {
                write!(f, "the service answered {}: {said}", self.status)
            }
            (CallKind::Status, None) => write!(f, "the service answered {}", self.status),
            (CallKind::TooLong, _) => {
                f.write_str("the answer is longer than is read")?;
                match self.long {
                    Some(long) => write!(f, "{}", long.clause()),
                    None => Ok(()),
                }
            }
            (CallKind::NotJson, _) => f.write_str("the answer is not JSON"),
        }
    }
}

impl std::error::Error for CallError {}

#[cfg(test)]
mod tests;
