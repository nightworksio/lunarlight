//! `Lunarlight\Json\Rpc…`: a JSON-RPC call and a server's reply written,
//! and what a server received and what a client was answered read, in 2.0
//! and in 1.0, over the crate's `rpc`.
//!
//! The values an envelope carries are handed over as the document's own
//! `Node`s, for the caller to read as it reads any JSON: the envelope is
//! read strictly, and nothing inside what it carries.

mod read;
mod write;

use ext_php_rs::convert::IntoZval;
use ext_php_rs::prelude::*;
use ext_php_rs::types::Zval;
use lunarlight_json::rpc::{Flaw, Id, Version};

pub(crate) use read::{Rpc, RpcAnswer, RpcBatched, RpcFault, RpcInvalid, RpcRequest};
pub(crate) use write::{RpcCall, RpcFailure, RpcReply};

use super::JsonNumber;
use crate::{enumeration, failure};

/// The version of JSON-RPC an envelope is written in, by how it is
/// written. An object PHP makes with no constructor holds the first.
#[php_enum]
#[php(name = "Lunarlight\\Json\\RpcVersion")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RpcVersion {
    /// 1.0: no `jsonrpc` member, an `id` on every call, and a `result` and
    /// an `error` on every answer.
    #[default]
    #[php(value = "1.0")]
    One,
    /// 2.0: `"jsonrpc": "2.0"` on every envelope.
    #[php(value = "2.0")]
    Two,
}

crate::mirrored::mirrored!(RpcVersion, Version, read and of, [One, Two]);

enumeration::enumeration!(
    /// What makes an envelope no JSON-RPC one, by the name each has in every
    /// language. An object PHP makes with no constructor holds the first, which
    /// PHP never makes of a final class of an extension. Its case `Empty` is
    /// named as one of PHP's words, which `#[php_enum]` refuses, so it is made
    /// by `enumeration!`.
    RpcFlaw = "Lunarlight\\Json\\RpcFlaw", default NotAnObject, [
        /// It is not an object.
        NotAnObject = "NotAnObject": "not_an_object",
        /// It has a key twice.
        Repeated = "Repeated": "repeated",
        /// Its `jsonrpc` is not `"2.0"`.
        Version = "Version": "version",
        /// A request's `method` is not a string, or it has none.
        Method = "Method": "method",
        /// A request's `params` is not an array or, in 2.0, an object, or a
        /// request of 1.0 has none.
        Params = "Params": "params",
        /// Its `id` is not a string, a number or `null`, or one it must have
        /// is missing.
        Id = "Id": "id",
        /// An answer has both a result and an error, or neither.
        Outcome = "Outcome": "outcome",
        /// An answer of 2.0 has an `error` that is not an object with an
        /// integer `code` and a string `message`, each once.
        Error = "Error": "error",
        /// A batch is an empty array.
        Empty = "Empty": "empty",
    ]
);

crate::mirrored::mirrored!(RpcFlaw, Flaw, read and some of, [
    NotAnObject, Repeated, Version, Method, Params, Id, Outcome, Error, Empty,
]);

impl RpcFlaw {
    /// The flaw's name, in `snake_case`: the same in every language.
    pub(super) const fn name(self) -> &'static str {
        self.read().name()
    }
}

/// An id as PHP holds it: a number as it is written, a string, or `null`.
/// `null` is what an object PHP makes with no constructor holds.
#[derive(Clone, Default)]
pub(super) enum HeldId {
    Number(String),
    String(String),
    #[default]
    Null,
}

impl HeldId {
    /// The id PHP gave: a string, a `JsonNumber`, or `null`.
    ///
    /// # Errors
    ///
    /// A `TypeError` for any other value.
    pub(super) fn given(id: &Zval) -> Result<Self, PhpException> {
        if id.is_null() {
            return Ok(Self::Null);
        }
        if let Some(text) = id.str() {
            return Ok(Self::String(text.to_owned()));
        }
        id.extract::<ClassRef<JsonNumber>>()
            .map(|number| Self::Number(number.0.clone()))
            .ok_or_else(|| failure::type_error("an id is a string, a JsonNumber or null"))
    }

    /// The crate's `id`, as PHP holds it.
    pub(super) fn of(id: Id<'_>) -> Self {
        match id {
            Id::Number(number) => Self::Number(number.written().into_owned()),
            Id::String(text) => Self::String(text.to_owned()),
            Id::Null => Self::Null,
        }
    }

    /// The crate's id, which borrows it. A number is held only as a
    /// `JsonNumber` or a reader holds one, each of which is read, so it is
    /// a number again.
    pub(super) fn id(&self) -> Id<'_> {
        match self {
            Self::Number(number) => Id::number(number).unwrap_or(Id::Null),
            Self::String(text) => Id::String(text),
            Self::Null => Id::Null,
        }
    }

    /// The id as PHP's value, or `null` where there is none.
    pub(super) fn php(id: Option<&Self>) -> Result<Zval, PhpException> {
        let mut php = Zval::new();
        match id {
            Some(Self::Number(number)) => {
                return JsonNumber(number.clone())
                    .into_zval(false)
                    .map_err(PhpException::from);
            }
            Some(Self::String(text)) => php.set_string(text, false)?,
            Some(Self::Null) | None => php.set_null(),
        }
        Ok(php)
    }
}
