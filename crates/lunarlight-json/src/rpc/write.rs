//! A call and a reply, written as compact JSON.

use super::{
    INTERNAL_ERROR, INVALID_PARAMS, INVALID_REQUEST, Id, METHOD_NOT_FOUND, PARSE_ERROR, Version,
};
use crate::New;

/// The parameters of a call: by position, or by name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Params<'v> {
    /// An array of values, the one kind 1.0 knows.
    Positional(Vec<New<'v>>),
    /// An object of values, its members in this order.
    Named(Vec<(&'v str, New<'v>)>),
}

impl Params<'_> {
    /// The parameters as compact JSON, onto `out`.
    fn write(&self, out: &mut String) {
        match self {
            Self::Positional(items) => {
                out.push('[');
                for (at, item) in items.iter().enumerate() {
                    comma(at, out);
                    item.compact_onto(out);
                }
                out.push(']');
            }
            Self::Named(members) => {
                out.push('{');
                for (at, (key, value)) in members.iter().enumerate() {
                    comma(at, out);
                    member(key, value, out);
                }
                out.push('}');
            }
        }
    }
}

/// The comma before the value at `at` of a list, which the first has none
/// of.
fn comma(at: usize, out: &mut String) {
    if at > 0 {
        out.push(',');
    }
}

/// The member `key` of an object, with `value`, as compact JSON onto `out`.
/// A call and a reply are written member by member, so that a value of the
/// caller's is read where it is and never copied to stand in an object.
fn member(key: &str, value: &New<'_>, out: &mut String) {
    New::String(key).compact_onto(out);
    out.push(':');
    value.compact_onto(out);
}

/// A call of a method, as a client writes one.
///
/// It is a notification, which is answered with nothing, until it is given
/// an id, and in 1.0 where it is given `null`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Call<'v> {
    version: Version,
    method: &'v str,
    params: Option<Params<'v>>,
    id: Option<Id<'v>>,
}

impl<'v> Call<'v> {
    /// A call of `method` in `version`, with no parameters and no id.
    #[must_use]
    pub const fn new(version: Version, method: &'v str) -> Self {
        Self {
            version,
            method,
            params: None,
            id: None,
        }
    }

    /// The same call, with `params`. A server of 1.0 reads an array of
    /// them; one that reads an object takes [`Params::Named`] as it is
    /// written.
    #[must_use]
    pub fn params(self, params: Params<'v>) -> Self {
        Self {
            params: Some(params),
            ..self
        }
    }

    /// The same call, named by `id`, which its answer repeats.
    #[must_use]
    pub fn id(self, id: Id<'v>) -> Self {
        Self {
            id: Some(id),
            ..self
        }
    }

    /// Whether it is answered with nothing: it has no id, or, in 1.0, the
    /// id `null`.
    #[must_use]
    pub const fn is_notification(&self) -> bool {
        self.version.notifies(self.id)
    }

    /// The call as compact JSON, its members in the order the
    /// specification writes them: `jsonrpc` in 2.0, `method`, `params` and
    /// `id`. In 2.0 a call with no parameters or no id leaves the member
    /// out; in 1.0 it writes `[]` and `null`, since every call of 1.0 has
    /// both.
    #[must_use]
    pub fn compact(&self) -> String {
        let mut out = String::from("{");
        if self.version == Version::Two {
            member("jsonrpc", &New::String(Version::Two.name()), &mut out);
            out.push(',');
        }
        member("method", &New::String(self.method), &mut out);
        match (&self.params, self.version) {
            (Some(params), _) => {
                out.push_str(",\"params\":");
                params.write(&mut out);
            }
            (None, Version::One) => out.push_str(",\"params\":[]"),
            (None, Version::Two) => {}
        }
        match (self.id, self.version) {
            (Some(id), _) => {
                out.push(',');
                member("id", &id.value(), &mut out);
            }
            (None, Version::One) => out.push_str(",\"id\":null"),
            (None, Version::Two) => {}
        }
        out.push('}');
        out
    }
}

/// Why a call failed, as a server answers it: a code, a message, and
/// anything more as `data`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure<'v> {
    code: i64,
    message: &'v str,
    data: Option<New<'v>>,
}

impl Failure<'static> {
    /// The text is no JSON.
    pub const PARSE_ERROR: Self = Self::new(PARSE_ERROR, "Parse error");
    /// The request is no JSON-RPC request.
    pub const INVALID_REQUEST: Self = Self::new(INVALID_REQUEST, "Invalid Request");
    /// The server has no such method.
    pub const METHOD_NOT_FOUND: Self = Self::new(METHOD_NOT_FOUND, "Method not found");
    /// The method does not take these parameters.
    pub const INVALID_PARAMS: Self = Self::new(INVALID_PARAMS, "Invalid params");
    /// The server failed within.
    pub const INTERNAL_ERROR: Self = Self::new(INTERNAL_ERROR, "Internal error");
}

impl<'v> Failure<'v> {
    /// A failure of `code`, said as `message`.
    #[must_use]
    pub const fn new(code: i64, message: &'v str) -> Self {
        Self {
            code,
            message,
            data: None,
        }
    }

    /// The same failure, with `data`, which says more of it.
    #[must_use]
    pub fn data(self, data: New<'v>) -> Self {
        Self {
            data: Some(data),
            ..self
        }
    }

    /// Its code.
    #[must_use]
    pub const fn code(&self) -> i64 {
        self.code
    }

    /// Its message.
    #[must_use]
    pub const fn message(&self) -> &'v str {
        self.message
    }

    /// The member `error` of a reply, which holds the failure, as compact
    /// JSON onto `out`.
    fn write(&self, out: &mut String) {
        out.push_str("\"error\":{");
        member("code", &New::from(self.code), out);
        out.push(',');
        member("message", &New::String(self.message), out);
        if let Some(data) = &self.data {
            out.push(',');
            member("data", data, out);
        }
        out.push('}');
    }
}

/// A server's answer to a call: what it gave, or why it failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply<'v> {
    version: Version,
    id: Id<'v>,
    outcome: Result<New<'v>, Failure<'v>>,
}

impl<'v> Reply<'v> {
    /// The answer `result` to the call named `id`, in `version`.
    #[must_use]
    pub const fn result(version: Version, id: Id<'v>, result: New<'v>) -> Self {
        Self {
            version,
            id,
            outcome: Ok(result),
        }
    }

    /// The answer that the call named `id` failed, as `failure` says, in
    /// `version`. A call whose id could not be read is answered to
    /// [`Id::Null`].
    #[must_use]
    pub const fn error(version: Version, id: Id<'v>, failure: Failure<'v>) -> Self {
        Self {
            version,
            id,
            outcome: Err(failure),
        }
    }

    /// The reply as compact JSON: in 2.0 `jsonrpc`, then `result` or
    /// `error`, then `id`; in 1.0 `result` and `error`, the one that does
    /// not hold `null`, then `id`.
    #[must_use]
    pub fn compact(&self) -> String {
        let mut out = String::from("{");
        if self.version == Version::Two {
            member("jsonrpc", &New::String(Version::Two.name()), &mut out);
            out.push(',');
        }
        match (&self.outcome, self.version) {
            (Ok(result), Version::Two) => member("result", result, &mut out),
            (Ok(result), Version::One) => {
                member("result", result, &mut out);
                out.push_str(",\"error\":null");
            }
            (Err(failure), Version::Two) => failure.write(&mut out),
            (Err(failure), Version::One) => {
                out.push_str("\"result\":null,");
                failure.write(&mut out);
            }
        }
        out.push(',');
        member("id", &self.id.value(), &mut out);
        out.push('}');
        out
    }
}

/// The calls or the replies `written`, each as its `compact` wrote it, as
/// one batch: an array of them, in their order. Nothing where there are
/// none, since an empty array is no batch, and a batch of notifications
/// alone is answered with nothing.
#[must_use]
pub fn batch(written: impl IntoIterator<Item = String>) -> Option<String> {
    let written: Vec<String> = written.into_iter().collect();
    if written.is_empty() {
        None
    } else {
        Some(format!("[{}]", written.join(",")))
    }
}
