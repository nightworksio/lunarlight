//! The name of a queue and the id of a message, each held to what every
//! host takes.

use std::fmt;

use lunarlight_http::IdempotencyKey;
use lunarlight_rand::{Random, RandomError};

/// The most bytes of a queue's name: Workers Queues take 63, and SQS 80.
pub const MOST_NAME_BYTES: usize = 63;

/// The most bytes of a message's id: SQS keeps a deduplication id of 128.
pub const MOST_ID_BYTES: usize = 128;

/// The name of a queue: lower-case ASCII letters, digits and hyphens, a
/// hyphen never first, and no more than [`MOST_NAME_BYTES`].
///
/// It is the name every host takes as it is: Workers Queues take no upper
/// case and no `_`, and SQS no more than 80 bytes. A host that keeps the
/// queues of several applications apart puts its own word before it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct QueueName(String);

impl QueueName {
    /// `name`, checked.
    ///
    /// # Errors
    ///
    /// [`Misnamed`] where it is empty, longer than [`MOST_NAME_BYTES`], or
    /// holds a byte it may not, naming where.
    pub fn new(name: &str) -> Result<Self, Misnamed> {
        let takes = |at: usize, byte: u8| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || (at > 0 && byte == b'-')
        };
        match refused(name, MOST_NAME_BYTES, takes) {
            Some((kind, at)) => Err(Misnamed {
                of: "a queue's name",
                kind,
                at,
            }),
            None => Ok(Self(name.to_owned())),
        }
    }

    /// The name, as written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for QueueName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// The id of a message: printable ASCII without a space, and no more than
/// [`MOST_ID_BYTES`].
///
/// A message sent twice under one id is one message: a queue kept in a
/// table keeps the first, and [`Once`](crate::Once) has the second done
/// as the first was. So an id names the work, not the sending: a message
/// that acts on a webhook's delivery takes the delivery's id, and the
/// webhook sent again is acted on once. Where the work has no name of its
/// own, [`drawn`](Self::drawn) gives one.
///
/// It is the alphabet and the length an SQS deduplication id takes. It is
/// no credential, and is shown wherever a message is.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MessageId(String);

impl MessageId {
    /// `id`, checked.
    ///
    /// # Errors
    ///
    /// [`Misnamed`] where it is empty, longer than [`MOST_ID_BYTES`], or
    /// holds a byte that is not printable ASCII, naming where.
    pub fn new(id: &str) -> Result<Self, Misnamed> {
        match refused(id, MOST_ID_BYTES, |_, byte| byte.is_ascii_graphic()) {
            Some((kind, at)) => Err(Misnamed {
                of: "a message's id",
                kind,
                at,
            }),
            None => Ok(Self(id.to_owned())),
        }
    }

    /// An id of sixteen bytes drawn from `random`, written as a version 4
    /// UUID, as `lunarlight-http` writes an idempotency key: two messages
    /// never share one.
    ///
    /// # Errors
    ///
    /// [`RandomError`] where `random` has no bytes to give. No id is made
    /// up in its place: one that another message may share would have the
    /// second taken for the first.
    pub fn drawn<R: Random + ?Sized>(random: &R) -> Result<Self, RandomError> {
        let mut bytes = [0; 16];
        random.fill(&mut bytes)?;
        Ok(Self(IdempotencyKey::from_random(bytes).as_str().to_owned()))
    }

    /// The id `digits` write: the 64 hexadecimal digits of a digest, which
    /// every host takes.
    pub(crate) fn digested(digits: &str) -> Self {
        Self(digits.to_owned())
    }

    /// The id, as written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for MessageId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Why `text` is refused, and where, or `None` where it is no more than
/// `most` bytes and `takes` each of them at its place.
fn refused(
    text: &str,
    most: usize,
    takes: impl Fn(usize, u8) -> bool,
) -> Option<(MisnamedKind, usize)> {
    if text.is_empty() {
        return Some((MisnamedKind::Empty, 0));
    }
    if text.len() > most {
        return Some((MisnamedKind::TooLong, most));
    }
    text.bytes()
        .enumerate()
        .find(|&(at, byte)| !takes(at, byte))
        .map(|(at, _)| (MisnamedKind::Character, at))
}

/// Why a queue's name or a message's id was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum MisnamedKind {
    /// It is empty.
    Empty,
    /// It is longer than it may be.
    TooLong,
    /// It holds a byte it may not.
    Character,
}

impl MisnamedKind {
    /// The kind's name, in `snake_case`: `empty`, `too_long` or
    /// `character`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Empty => "empty",
            Self::TooLong => "too_long",
            Self::Character => "character",
        }
    }
}

/// A queue's name or a message's id that was refused: why, and where.
///
/// It never quotes what was refused, which may have been meant as
/// something else.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Misnamed {
    of: &'static str,
    kind: MisnamedKind,
    at: usize,
}

impl Misnamed {
    /// Why it was refused.
    #[must_use]
    pub const fn reason(&self) -> MisnamedKind {
        self.kind
    }

    /// The kind's name, the one a caller matches: as
    /// [`MisnamedKind::name`] says.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.kind.name()
    }

    /// The place of the byte it may not hold, counted from 0; for one too
    /// long, the most bytes it may have; and 0 for one that is empty.
    #[must_use]
    pub const fn at(&self) -> usize {
        self.at
    }
}

impl fmt::Display for Misnamed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { of, kind, at } = self;
        match kind {
            MisnamedKind::Empty => write!(f, "{of} is empty"),
            MisnamedKind::TooLong => write!(f, "{of} is longer than {at} bytes"),
            MisnamedKind::Character => write!(f, "{of} may not hold the byte at {at}"),
        }
    }
}

impl std::error::Error for Misnamed {}

#[cfg(test)]
mod tests;
