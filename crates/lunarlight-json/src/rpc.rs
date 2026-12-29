//! JSON-RPC: a call written and its answer read, and a server's side of
//! both, in version 2.0 and in 1.0.
//!
//! A service that speaks JSON-RPC is asked with one envelope and answers
//! with another, and the envelope is small enough that each client writes
//! its own and reads the answer leniently: a result where there was none, a
//! code that is not a number, an error read as a success. So both sides are
//! written here once, by the specifications: version 2.0, with its
//! `"jsonrpc": "2.0"`, its batches and its notifications without an `id`,
//! and version 1.0, without that member, whose call always has an `id`
//! (`null` for a notification) and whose answer has a `result` and an
//! `error`, one of them `null`.
//!
//! - [`Call`] writes a call, with its [`Params`] and its [`Id`], and
//!   [`Reply`] writes a server's answer, a result or a [`Failure`];
//!   [`batch`] puts several in one array.
//! - [`requests`] reads what a server received, and [`answers`] what a
//!   client was answered, each from a [`Document`](crate::Document): one
//!   envelope or a batch of them ([`Batched`]), each a [`Request`] or an
//!   [`Answer`] with a [`Fault`], or [`Invalid`], with the [`Flaw`] that
//!   makes it so, the byte it is at, and the `id` where one was read, so
//!   that a server answers it as the specification asks.
//!
//! The values a call carries, its parameters and its result, are handed
//! over as the document's own [`Node`](crate::Node)s, with their bytes, for
//! the caller to read as it reads any JSON: this reads the envelope and
//! nothing inside what it carries. An envelope with a key twice is refused
//! (`repeated`), since readers disagree on which of the two counts, and a
//! member the specification does not name is passed over.

use std::fmt;

use lunarlight_said::{Message, Sentence};

use crate::{Error, New, Number, messages};

mod read;
mod write;

pub use read::{Answer, Fault, Request, answers, requests};
pub use write::{Call, Failure, Params, Reply, batch};

/// The code of a text that is no JSON.
pub const PARSE_ERROR: i64 = -32_700;

/// The code of a request that is no JSON-RPC request.
pub const INVALID_REQUEST: i64 = -32_600;

/// The code of a method the server does not have.
pub const METHOD_NOT_FOUND: i64 = -32_601;

/// The code of parameters the method does not take.
pub const INVALID_PARAMS: i64 = -32_602;

/// The code of an error within the server.
pub const INTERNAL_ERROR: i64 = -32_603;

/// The version of JSON-RPC an envelope is written in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Version {
    /// 1.0: no `jsonrpc` member, an `id` on every call, and a `result` and
    /// an `error` on every answer.
    One,
    /// 2.0: `"jsonrpc": "2.0"` on every envelope.
    Two,
}

impl Version {
    /// The version as it is written: `1.0` or `2.0`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::One => "1.0",
            Self::Two => "2.0",
        }
    }

    /// Whether a call in this version named by `id` is answered with
    /// nothing: it has no id, or, in 1.0, the id `null`. A call that is
    /// read and one that is written are told apart the same way.
    pub(crate) const fn notifies(self, id: Option<Id<'_>>) -> bool {
        matches!((self, id), (_, None) | (Self::One, Some(Id::Null)))
    }
}

/// What a call is named by, which its answer repeats: a string, a number
/// as it is written, or `null`.
///
/// A number is kept as it is written, so `1` and `1.0` are two ids, as the
/// texts that name them are. One a caller gives is made by [`Id::number`],
/// which reads it first: an id taken as text from elsewhere is then written
/// as one number, and never as members of the envelope.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Id<'a> {
    /// A number, as it is written.
    Number(Number<'a>),
    /// A string, as it reads once its escapes are read.
    String(&'a str),
    /// `null`.
    Null,
}

impl<'a> Id<'a> {
    /// The id `written`, a number as it is written.
    ///
    /// ```
    /// use lunarlight_json::Kind;
    /// use lunarlight_json::rpc::{Call, Id, Version};
    ///
    /// let call = Call::new(Version::Two, "m").id(Id::number("1")?);
    /// assert_eq!(call.compact(), r#"{"jsonrpc":"2.0","method":"m","id":1}"#);
    /// let members = Id::number(r#"1,"method":"drop""#).unwrap_err();
    /// assert_eq!(members.reason(), Kind::Spelling);
    /// # Ok::<(), lunarlight_json::Error>(())
    /// ```
    ///
    /// # Errors
    ///
    /// [`Kind::Spelling`](crate::Kind::Spelling) where JSON does not spell
    /// a number so.
    pub fn number(written: &'a str) -> Result<Self, Error> {
        Number::checked(written).map(Self::Number)
    }

    /// The id as a value to write.
    #[must_use]
    pub const fn value(self) -> New<'a> {
        match self {
            Self::Number(number) => New::Number(number),
            Self::String(text) => New::String(text),
            Self::Null => New::Null,
        }
    }
}

impl fmt::Debug for Id<'_> {
    /// Which kind of id it is and how long, and not what it says: an id
    /// read is another system's words, and a string may be a credential.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Number(number) => f
                .debug_struct("Number")
                .field("bytes", &number.written().len())
                .finish(),
            Self::String(text) => f
                .debug_struct("String")
                .field("bytes", &text.len())
                .finish(),
            Self::Null => f.write_str("Null"),
        }
    }
}

/// One envelope, or a batch of them, as they were written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Batched<T> {
    /// One envelope, or what stands where one would.
    One(T),
    /// An array of envelopes, each read on its own, in their order.
    Batch(Vec<T>),
}

/// What makes an envelope no JSON-RPC one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Flaw {
    /// It is not an object.
    NotAnObject,
    /// It has a key twice.
    Repeated,
    /// Its `jsonrpc` is not `"2.0"`.
    Version,
    /// A request's `method` is not a string, or it has none.
    Method,
    /// A request's `params` is not an array or, in 2.0, an object, or a
    /// request of 1.0 has none.
    Params,
    /// Its `id` is not a string, a number or `null`, a request of 1.0 or
    /// an answer of 2.0 has none.
    Id,
    /// An answer of 2.0 has both a `result` and an `error`, or neither; one
    /// of 1.0 has both not `null`, or neither.
    Outcome,
    /// An answer of 2.0 has an `error` that is not an object with an
    /// integer `code` and a string `message`, each once.
    Error,
    /// A batch is an empty array.
    Empty,
}

impl Flaw {
    /// The flaw's name, in `snake_case`: the same in every language,
    /// whatever the message is worded as.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::NotAnObject => "not_an_object",
            Self::Repeated => "repeated",
            Self::Version => "version",
            Self::Method => "method",
            Self::Params => "params",
            Self::Id => "id",
            Self::Outcome => "outcome",
            Self::Error => "error",
            Self::Empty => "empty",
        }
    }

    /// What it says of the envelope, with its id, for whoever puts it into
    /// another language.
    #[must_use]
    pub const fn message(self) -> Sentence<'static> {
        match self {
            Self::NotAnObject => messages::envelope_not_an_object(),
            Self::Repeated => messages::envelope_repeated(),
            Self::Version => messages::envelope_version(),
            Self::Method => messages::envelope_method(),
            Self::Params => messages::envelope_params(),
            Self::Id => messages::envelope_id(),
            Self::Outcome => messages::envelope_outcome(),
            Self::Error => messages::envelope_error(),
            Self::Empty => messages::envelope_empty(),
        }
    }
}

// What is wrong and where, never what the envelope says.
lunarlight_said::says!(Flaw, Invalid<'_>);

/// An envelope that is no JSON-RPC one: what is wrong, where, the version a
/// reply to it is written in, and its `id` where it has one that could be
/// read, which a reply repeats.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Invalid<'d> {
    reason: Flaw,
    at: usize,
    version: Version,
    id: Option<Id<'d>>,
}

impl<'d> Invalid<'d> {
    /// The envelope flawed by `reason` at the byte `at`, answered in
    /// `version`, with the `id` read before the flaw. The reader makes its
    /// own; a caller makes one to hold an envelope it was told of, or to
    /// test what it does with one.
    #[must_use]
    pub const fn new(reason: Flaw, at: usize, version: Version, id: Option<Id<'d>>) -> Self {
        Self {
            reason,
            at,
            version,
            id,
        }
    }

    /// What is wrong.
    #[must_use]
    pub const fn reason(&self) -> Flaw {
        self.reason
    }

    /// The flaw's name, as [`Flaw::name`] gives it.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.reason.name()
    }

    /// The byte of the text the flaw is at: the value that is wrong, the
    /// key written a second time, or the envelope that lacks a member.
    #[must_use]
    pub const fn at(&self) -> usize {
        self.at
    }

    /// The version a reply is written in: 1.0 for an object with no
    /// `jsonrpc`, and 2.0 otherwise.
    #[must_use]
    pub const fn version(&self) -> Version {
        self.version
    }

    /// Its `id`, where it has one that was read before the flaw was found.
    #[must_use]
    pub const fn id(&self) -> Option<Id<'d>> {
        self.id
    }

    /// The reply a server answers it with: [`INVALID_REQUEST`], to its
    /// `id`, or to `null` where none was read.
    #[must_use]
    pub fn reply(&self) -> Reply<'d> {
        let id = self.id.unwrap_or(Id::Null);
        Reply::error(self.version, id, Failure::INVALID_REQUEST)
    }

    /// What it says, with its id, for whoever puts it into another
    /// language: the flaw's message and the byte, and not the envelope's id.
    #[must_use]
    pub fn message(&self) -> Message<'_> {
        messages::placed_envelope(&self.reason, self.at)
    }
}

impl std::error::Error for Invalid<'_> {}

#[cfg(test)]
mod tests;
