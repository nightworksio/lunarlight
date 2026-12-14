//! What a server received and what a client was answered, read from a
//! document.

use std::collections::BTreeSet;
use std::fmt;

use super::{Batched, Flaw, Id, Invalid, Version};
use crate::{Document, Node, Value};

/// The largest integer a double holds exactly, 2⁵³ − 1: a code past it is
/// read as another number by every reader that reads JSON as doubles.
const MOST_CODE: i64 = 9_007_199_254_740_991;

/// The smallest such integer, −(2⁵³ − 1).
const LEAST_CODE: i64 = -9_007_199_254_740_991;

/// A call a server received.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Request<'d> {
    version: Version,
    method: &'d str,
    params: Option<Node<'d>>,
    id: Option<Id<'d>>,
}

impl<'d> Request<'d> {
    /// The version it is written in.
    #[must_use]
    pub const fn version(&self) -> Version {
        self.version
    }

    /// The method it calls.
    #[must_use]
    pub const fn method(&self) -> &'d str {
        self.method
    }

    /// Its parameters, an array or an object, where it has them.
    #[must_use]
    pub const fn params(&self) -> Option<Node<'d>> {
        self.params
    }

    /// Its id, where it has one.
    #[must_use]
    pub const fn id(&self) -> Option<Id<'d>> {
        self.id
    }

    /// Whether it is answered with nothing: it has no id, or, in 1.0, the
    /// id `null`.
    #[must_use]
    pub const fn is_notification(&self) -> bool {
        matches!(
            (self.version, self.id),
            (_, None) | (Version::One, Some(Id::Null))
        )
    }
}

impl fmt::Debug for Request<'_> {
    /// Its version, how long its method is, and where its parameters and
    /// its id are, and not what they say: the method is another system's
    /// words, and the parameters may hold a credential.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Request")
            .field("version", &self.version)
            .field("method_bytes", &self.method.len())
            .field("params", &self.params)
            .field("id", &self.id)
            .finish()
    }
}

/// An answer a client received: what the call gave, or why it failed.
///
/// Its `Debug` shows what its id, its result and its fault show, and none
/// of them shows what the answer says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Answer<'d> {
    version: Version,
    id: Option<Id<'d>>,
    outcome: Result<Node<'d>, Fault<'d>>,
}

impl<'d> Answer<'d> {
    /// The version it is written in.
    #[must_use]
    pub const fn version(&self) -> Version {
        self.version
    }

    /// The id of the call it answers. An answer of 2.0 always has one; one
    /// of 1.0 may leave it out, as a server does that was asked without
    /// one.
    #[must_use]
    pub const fn id(&self) -> Option<Id<'d>> {
        self.id
    }

    /// What the call gave, `null` among the values it may give, or why it
    /// failed.
    ///
    /// # Errors
    ///
    /// Where the call failed, as the [`Fault`] says.
    pub const fn outcome(&self) -> Result<Node<'d>, &Fault<'d>> {
        match &self.outcome {
            Ok(result) => Ok(*result),
            Err(fault) => Err(fault),
        }
    }
}

/// Why a call failed, as an answer says it.
///
/// In 2.0 it is an object with an integer `code` and a string `message`;
/// 1.0 names no shape, so there either may be missing, and the whole error
/// is [`node`](Self::node).
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Fault<'d> {
    code: Option<i64>,
    message: Option<&'d str>,
    data: Option<Node<'d>>,
    node: Node<'d>,
}

impl<'d> Fault<'d> {
    /// Its code, where it is an integer within ±(2⁵³ − 1).
    #[must_use]
    pub const fn code(&self) -> Option<i64> {
        self.code
    }

    /// Its message, where it is a string.
    #[must_use]
    pub const fn message(&self) -> Option<&'d str> {
        self.message
    }

    /// What it says more, its `data`, where it has any.
    #[must_use]
    pub const fn data(&self) -> Option<Node<'d>> {
        self.data
    }

    /// The whole error, as it is written.
    #[must_use]
    pub const fn node(&self) -> Node<'d> {
        self.node
    }
}

impl fmt::Debug for Fault<'_> {
    /// Its code, how long its message is, and where its data and the whole
    /// error are, and not what the message says: it is another system's
    /// words, which may quote what it was sent.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Fault")
            .field("code", &self.code)
            .field("message_bytes", &self.message.map(str::len))
            .field("data", &self.data)
            .field("node", &self.node)
            .finish()
    }
}

/// The calls a server received in `document`: one, or a batch, each read
/// on its own, so one that is invalid leaves the others to be answered.
///
/// An empty array is one invalid envelope ([`Flaw::Empty`]), answered with
/// one reply, as 2.0 asks.
#[must_use]
pub fn requests<'d>(document: &'d Document<'_>) -> Batched<Result<Request<'d>, Invalid<'d>>> {
    batched(document.root(), request)
}

/// The answers a client received in `document`: one, or a batch, each
/// read on its own. A server answers a batch it could not read with one
/// error, so a client that sent a batch reads one answer as well.
#[must_use]
pub fn answers<'d>(document: &'d Document<'_>) -> Batched<Result<Answer<'d>, Invalid<'d>>> {
    batched(document.root(), answer)
}

/// `root` read as one envelope, by `one`, or as a batch of them.
fn batched<'d, T>(
    root: Node<'d>,
    one: fn(Node<'d>) -> Result<T, Invalid<'d>>,
) -> Batched<Result<T, Invalid<'d>>> {
    match root.value() {
        Value::Array(array) if array.is_empty() => Batched::One(Err(Invalid::new(
            Flaw::Empty,
            root.span().start,
            Version::Two,
            None,
        ))),
        Value::Array(array) => Batched::Batch(array.items().map(one).collect()),
        _ => Batched::One(one(root)),
    }
}

/// What every envelope has: its members, its version and its id.
struct Envelope<'d> {
    start: usize,
    members: Vec<Node<'d>>,
    version: Version,
    id: Option<Id<'d>>,
}

impl<'d> Envelope<'d> {
    /// The value of the member `name`, where there is one.
    fn get(&self, name: &str) -> Option<Node<'d>> {
        self.members
            .iter()
            .find(|member| member.name() == name)
            .copied()
    }

    /// `flaw` at `at`, of this envelope.
    const fn invalid(&self, flaw: Flaw, at: usize) -> Invalid<'d> {
        Invalid::new(flaw, at, self.version, self.id)
    }
}

/// `node` read as an envelope: an object with each key once, an `id` that
/// is a string, a number or `null`, and a `jsonrpc` of `"2.0"`, where it
/// has one.
///
/// The id is read before the version, so that a reply to an envelope of
/// a version that is not 2.0 repeats it.
fn envelope(node: Node<'_>) -> Result<Envelope<'_>, Invalid<'_>> {
    let start = node.span().start;
    let Value::Object(object) = node.value() else {
        return Err(Invalid::new(Flaw::NotAnObject, start, Version::Two, None));
    };
    let members: Vec<Node<'_>> = object.members().collect();
    let mut seen = BTreeSet::new();
    if let Some(again) = members.iter().find(|member| !seen.insert(member.name())) {
        let at = again
            .key()
            .map_or(again.span().start, |key| key.span().start);
        return Err(Invalid::new(Flaw::Repeated, at, Version::Two, None));
    }
    let mut envelope = Envelope {
        start,
        members,
        version: Version::One,
        id: None,
    };
    let marked = envelope.get("jsonrpc");
    if marked.is_some() {
        envelope.version = Version::Two;
    }
    if let Some(id) = envelope.get("id") {
        let read = id_of(id).ok_or_else(|| envelope.invalid(Flaw::Id, id.span().start))?;
        envelope.id = Some(read);
    }
    if let Some(marked) = marked
        && marked.as_str() != Some(Version::Two.name())
    {
        return Err(envelope.invalid(Flaw::Version, marked.span().start));
    }
    Ok(envelope)
}

/// `node` as an id, where it is a string, a number or `null`.
fn id_of(node: Node<'_>) -> Option<Id<'_>> {
    match node.value() {
        Value::String(text) => Some(Id::String(text)),
        Value::Number(number) => Some(Id::Number(number)),
        Value::Null => Some(Id::Null),
        Value::Bool(_) | Value::Array(_) | Value::Object(_) => None,
    }
}

/// `node` read as a call.
fn request(node: Node<'_>) -> Result<Request<'_>, Invalid<'_>> {
    let envelope = envelope(node)?;
    let method = match envelope.get("method") {
        Some(method) => method
            .as_str()
            .ok_or_else(|| envelope.invalid(Flaw::Method, method.span().start))?,
        None => return Err(envelope.invalid(Flaw::Method, envelope.start)),
    };
    let params = match (envelope.get("params"), envelope.version) {
        (None, Version::Two) => None,
        (None, Version::One) => return Err(envelope.invalid(Flaw::Params, envelope.start)),
        (Some(params), version) => match (params.value(), version) {
            (Value::Array(_), _) | (Value::Object(_), Version::Two) => Some(params),
            _ => return Err(envelope.invalid(Flaw::Params, params.span().start)),
        },
    };
    if envelope.version == Version::One && envelope.id.is_none() {
        return Err(envelope.invalid(Flaw::Id, envelope.start));
    }
    Ok(Request {
        version: envelope.version,
        method,
        params,
        id: envelope.id,
    })
}

/// `node` read as an answer.
fn answer(node: Node<'_>) -> Result<Answer<'_>, Invalid<'_>> {
    let envelope = envelope(node)?;
    let outcome = match envelope.version {
        Version::Two => {
            if envelope.id.is_none() {
                return Err(envelope.invalid(Flaw::Id, envelope.start));
            }
            match (envelope.get("result"), envelope.get("error")) {
                (Some(result), None) => Ok(result),
                (None, Some(error)) => Err(fault(error, Version::Two)
                    .ok_or_else(|| envelope.invalid(Flaw::Error, error.span().start))?),
                _ => return Err(envelope.invalid(Flaw::Outcome, envelope.start)),
            }
        }
        Version::One => {
            let given = |name| envelope.get(name).filter(|node| !is_null(*node));
            match (envelope.get("result"), given("error")) {
                (Some(result), None) => Ok(result),
                (result, Some(error)) if result.is_none_or(is_null) => {
                    Err(fault(error, Version::One)
                        .ok_or_else(|| envelope.invalid(Flaw::Error, error.span().start))?)
                }
                _ => return Err(envelope.invalid(Flaw::Outcome, envelope.start)),
            }
        }
    };
    Ok(Answer {
        version: envelope.version,
        id: envelope.id,
        outcome,
    })
}

/// Whether `node` is `null`.
fn is_null(node: Node<'_>) -> bool {
    matches!(node.value(), Value::Null)
}

/// `node`, an answer's `error`, read as a fault: in 2.0, nothing where it
/// is not an object with an integer code and a string message, each once.
fn fault(node: Node<'_>, version: Version) -> Option<Fault<'_>> {
    let (code, message, data) = match node.value() {
        Value::Object(object) if object.members().all(|member| !member.is_shadowed()) => (
            object.get("code").and_then(code_of),
            object.get("message").and_then(|message| message.as_str()),
            object.get("data"),
        ),
        _ => (None, None, None),
    };
    if version == Version::Two && (code.is_none() || message.is_none()) {
        return None;
    }
    Some(Fault {
        code,
        message,
        data,
        node,
    })
}

/// `node` as a code: an integer written without a fraction or an exponent,
/// within ±(2⁵³ − 1), which every language reads as the same number.
fn code_of(node: Node<'_>) -> Option<i64> {
    let Value::Number(written) = node.value() else {
        return None;
    };
    let digits = written.strip_prefix('-').unwrap_or(written);
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    written
        .parse::<i64>()
        .ok()
        .filter(|code| (LEAST_CODE..=MOST_CODE).contains(code))
}
