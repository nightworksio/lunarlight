//! Where a span stands in its trace, read from a request's `traceparent`
//! and `tracestate` and written onto the requests it sends on, as W3C Trace
//! Context has it.
//!
//! The two headers are values of HTTP's, as a cookie or a link is: a
//! tracer reads and writes them, and so does a message that carries a
//! trace without making one, as a CloudEvent and a queue's message do,
//! which need no tracer for it.

use std::fmt;

use lunarlight_bytes::is_lower_hex;
use lunarlight_secret::SecretText;

use crate::Request;

mod id;

pub use id::{SpanId, TraceId};

/// The header a span's trace and its place in it are carried in.
pub const TRACEPARENT: &str = "traceparent";

/// The header what the services of a trace keep of their own is carried
/// in.
pub const TRACESTATE: &str = "tracestate";

/// The one version of `traceparent` W3C Trace Context writes, which is the
/// one written here.
const VERSION: &str = "00";

/// The length of a `traceparent` of version `00`, and the least of any
/// version.
const LENGTH: usize = 55;

/// The most members a `tracestate` holds.
pub const MOST_MEMBERS: usize = 32;

/// The longest key of a `tracestate`'s member.
const MOST_KEY: usize = 256;

/// The longest tenant of a key of the form `tenant@system`.
const MOST_TENANT: usize = 241;

/// The longest system of a key of the form `tenant@system`.
const MOST_SYSTEM: usize = 14;

/// The longest value of a `tracestate`'s member.
const MOST_VALUE: usize = 256;

/// Where a span stands: the trace it is a part of, its own id, whether the
/// trace is sampled, and what the services of the trace keep of their own.
///
/// A context read from a request is remote: its span is another service's,
/// whose child the request's span is.
#[derive(Clone, PartialEq, Eq)]
pub struct SpanContext {
    trace: TraceId,
    span: SpanId,
    sampled: bool,
    remote: bool,
    state: TraceState,
}

impl SpanContext {
    /// The context of the span `span` of the trace `trace`, sampled where
    /// `sampled` says, made here and carrying no state of another
    /// service's.
    #[must_use]
    pub const fn new(trace: TraceId, span: SpanId, sampled: bool) -> Self {
        Self {
            trace,
            span,
            sampled,
            remote: false,
            state: TraceState::new(),
        }
    }

    /// The same context, carrying `state`.
    #[must_use]
    pub fn with_state(mut self, state: TraceState) -> Self {
        self.state = state;
        self
    }

    /// The context a request was sent with, as its `traceparent` and its
    /// `tracestate` say: none where it carries no `traceparent`, carries
    /// more than one, or one that cannot be read, as W3C Trace Context has
    /// a service then begin a trace of its own. A `tracestate` that cannot
    /// be read is passed over, and the trace is carried on without it.
    ///
    /// `headers` are the request's, each a name and its value's bytes, in
    /// the order they came, as any server hands them over; a name is
    /// matched in any case, as HTTP's are, and a value that is not text is
    /// one that cannot be read.
    #[must_use]
    pub fn received<N, V>(headers: impl IntoIterator<Item = (N, V)>) -> Option<Self>
    where
        N: AsRef<str>,
        V: AsRef<[u8]>,
    {
        let mut parents = Vec::new();
        let mut states = Vec::new();
        for (name, value) in headers {
            let name = name.as_ref();
            let value = std::str::from_utf8(value.as_ref()).ok().map(str::to_owned);
            if name.eq_ignore_ascii_case(TRACEPARENT) {
                parents.push(value);
            } else if name.eq_ignore_ascii_case(TRACESTATE) {
                states.push(value);
            }
        }
        let [parent] = parents.as_slice() else {
            return None;
        };
        let context = read_traceparent(parent.as_deref()?).ok()?;
        let states: Option<Vec<&str>> = states.iter().map(Option::as_deref).collect();
        let state = states
            .and_then(|states| TraceState::read(states).ok())
            .unwrap_or_default();
        Some(context.with_state(state))
    }

    /// The id of its trace.
    #[must_use]
    pub const fn trace_id(&self) -> TraceId {
        self.trace
    }

    /// The id of its span.
    #[must_use]
    pub const fn span_id(&self) -> SpanId {
        self.span
    }

    /// Whether the trace is sampled: whether its spans are recorded.
    #[must_use]
    pub const fn is_sampled(&self) -> bool {
        self.sampled
    }

    /// Whether its span is another service's, read from a request.
    #[must_use]
    pub const fn is_remote(&self) -> bool {
        self.remote
    }

    /// What the services of the trace keep of their own.
    #[must_use]
    pub const fn state(&self) -> &TraceState {
        &self.state
    }

    /// Its `traceparent`, of version `00`: its trace, its span, and its
    /// flags, of which W3C Trace Context's first level knows the one that
    /// says it is sampled.
    #[must_use]
    pub fn traceparent(&self) -> String {
        format!(
            "{VERSION}-{}-{}-{:02x}",
            self.trace,
            self.span,
            self.flags()
        )
    }

    /// The flags its `traceparent` and an OTLP record carry, of which W3C
    /// Trace Context's first level knows the lowest bit alone, which says
    /// the trace is sampled.
    #[must_use]
    pub const fn flags(&self) -> u8 {
        if self.sampled { 1 } else { 0 }
    }

    /// `request` carrying the context on to the service it is sent to: its
    /// `traceparent`, and its `tracestate` where it holds a member, each in
    /// place of any the request carried.
    #[must_use]
    pub fn carried_by(&self, request: Request) -> Request {
        let request = request.replacing(TRACEPARENT, SecretText::plain(self.traceparent()));
        if self.state.is_empty() {
            return request;
        }
        request.replacing(TRACESTATE, SecretText::plain(self.state.to_string()))
    }
}

/// Its ids, whether it is sampled and remote, and its state's keys: a
/// value of the state is another service's to show.
impl fmt::Debug for SpanContext {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SpanContext")
            .field("trace", &self.trace)
            .field("span", &self.span)
            .field("sampled", &self.sampled)
            .field("remote", &self.remote)
            .field("state", &self.state)
            .finish()
    }
}

/// What the services of a trace keep of their own, each under a key of its
/// own, as a `tracestate` carries it: the list of members, at most
/// [`MOST_MEMBERS`], each key once.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct TraceState(Vec<(String, String)>);

impl TraceState {
    /// No member.
    #[must_use]
    pub const fn new() -> Self {
        Self(Vec::new())
    }

    /// The members the `tracestate` headers `values` hold, in their order,
    /// the members of each header after those of the one before, as HTTP
    /// joins the values of a field sent more than once.
    ///
    /// The space and the tab around a member are passed over, and so is a
    /// member that is nothing else, as W3C Trace Context reads a list.
    ///
    /// # Errors
    ///
    /// [`TraceStateError`], where a member has no `=`, a key or a value
    /// is not of the form W3C Trace Context writes it in, a key is given
    /// twice, or there are more than [`MOST_MEMBERS`].
    pub fn read<'v>(values: impl IntoIterator<Item = &'v str>) -> Result<Self, TraceStateError> {
        let mut members: Vec<(String, String)> = Vec::new();
        let listed = values.into_iter().flat_map(|value| value.split(','));
        for member in listed.map(|member| member.trim_matches([' ', '\t'])) {
            if member.is_empty() {
                continue;
            }
            let (key, value) = member.split_once('=').ok_or(TraceStateError::Member)?;
            if !is_key(key) {
                return Err(TraceStateError::Key);
            }
            if !is_value(value) {
                return Err(TraceStateError::Value);
            }
            if members.iter().any(|(kept, _)| kept == key) {
                return Err(TraceStateError::Repeated);
            }
            if members.len() == MOST_MEMBERS {
                return Err(TraceStateError::TooMany);
            }
            members.push((key.to_owned(), value.to_owned()));
        }
        Ok(Self(members))
    }

    /// Each member's key and value, in their order.
    pub fn members(&self) -> impl Iterator<Item = (&str, &str)> {
        self.0
            .iter()
            .map(|(key, value)| (key.as_str(), value.as_str()))
    }

    /// Whether it holds no member.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// Its members as a `tracestate` carries them: each `key=value`, with a
/// `,` between them.
impl fmt::Display for TraceState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (place, (key, value)) in self.0.iter().enumerate() {
            if place > 0 {
                f.write_str(",")?;
            }
            write!(f, "{key}={value}")?;
        }
        Ok(())
    }
}

/// Its keys: a value is another service's to show.
impl fmt::Debug for TraceState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list()
            .entries(self.0.iter().map(|(key, _)| key))
            .finish()
    }
}

/// The context a `traceparent` carries, remote and with no state: its
/// trace, its parent's span, and whether it is sampled.
///
/// A version after `00` is read as far as `00` is, and what it writes after
/// that is passed over where it begins with a `-`, as W3C Trace Context has
/// a service read a version it does not know. The space and the tab around
/// it are passed over.
///
/// # Errors
///
/// [`TraceparentError`], where it is not of the form W3C Trace Context
/// writes it in, is of the version `ff`, which none is, is of the version
/// `00` with more after its flags, or names a trace or a parent that is all
/// zero.
pub fn read_traceparent(text: &str) -> Result<SpanContext, TraceparentError> {
    let text = text.trim_matches([' ', '\t']);
    let field = |from: usize, to: usize| {
        text.get(from..to)
            .filter(|digits| is_lower_hex(digits))
            .ok_or(TraceparentError::Malformed)
    };
    let (version, trace, parent, flags) =
        (field(0, 2)?, field(3, 35)?, field(36, 52)?, field(53, 55)?);
    let bytes = text.as_bytes();
    if [2, 35, 52]
        .iter()
        .any(|place| bytes.get(*place) != Some(&b'-'))
    {
        return Err(TraceparentError::Malformed);
    }
    if version == "ff" {
        return Err(TraceparentError::ForbiddenVersion);
    }
    if bytes.len() > LENGTH {
        if version == VERSION {
            return Err(TraceparentError::Trailing);
        }
        if bytes.get(LENGTH) != Some(&b'-') {
            return Err(TraceparentError::Malformed);
        }
    }
    let trace = TraceId::from_hex(trace).ok_or(TraceparentError::ZeroTraceId)?;
    let parent = SpanId::from_hex(parent).ok_or(TraceparentError::ZeroParentId)?;
    // Of the flags, the first level knows the lowest bit alone, which says
    // the trace is sampled.
    let sampled = u8::from_str_radix(flags, 16).is_ok_and(|flags| flags & 1 == 1);
    Ok(SpanContext {
        remote: true,
        ..SpanContext::new(trace, parent, sampled)
    })
}

/// Why a `traceparent` was not read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum TraceparentError {
    /// It is not four fields of hexadecimal digits in lower case, of two,
    /// thirty-two, sixteen and two digits, with a `-` between them.
    Malformed,
    /// It is of the version `ff`, which W3C Trace Context holds to be none.
    ForbiddenVersion,
    /// It is of the version `00`, and has more after its flags.
    Trailing,
    /// It names a trace that is all zero.
    ZeroTraceId,
    /// It names a parent that is all zero.
    ZeroParentId,
}

impl TraceparentError {
    /// Its kind, in `snake_case`: what a caller matches on, whatever the
    /// message is worded as.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::Malformed => "malformed",
            Self::ForbiddenVersion => "forbidden_version",
            Self::Trailing => "trailing",
            Self::ZeroTraceId => "zero_trace_id",
            Self::ZeroParentId => "zero_parent_id",
        }
    }
}

impl fmt::Display for TraceparentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Malformed => "the traceparent is not of the form W3C Trace Context writes",
            Self::ForbiddenVersion => "the traceparent is of the version ff, which is none",
            Self::Trailing => "the traceparent of version 00 has more after its flags",
            Self::ZeroTraceId => "the traceparent names a trace that is all zero",
            Self::ZeroParentId => "the traceparent names a parent that is all zero",
        })
    }
}

impl std::error::Error for TraceparentError {}

/// Why a `tracestate` was not read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum TraceStateError {
    /// A member has no `=` between its key and its value.
    Member,
    /// A key is not of the form W3C Trace Context writes one in.
    Key,
    /// A value is not of the form W3C Trace Context writes one in.
    Value,
    /// A key is given twice.
    Repeated,
    /// It holds more than [`MOST_MEMBERS`] members.
    TooMany,
}

impl TraceStateError {
    /// Its kind, in `snake_case`: what a caller matches on, whatever the
    /// message is worded as.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::Member => "member",
            Self::Key => "key",
            Self::Value => "value",
            Self::Repeated => "repeated",
            Self::TooMany => "too_many",
        }
    }
}

impl fmt::Display for TraceStateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Member => "a member of the tracestate has no `=`",
            Self::Key => "a key of the tracestate is not of the form W3C Trace Context writes",
            Self::Value => "a value of the tracestate is not of the form W3C Trace Context writes",
            Self::Repeated => "a key of the tracestate is given twice",
            Self::TooMany => "the tracestate holds more than 32 members",
        })
    }
}

impl std::error::Error for TraceStateError {}

/// Whether `key` is a key of a `tracestate`'s member: a simple key, a
/// lower-case letter and up to 255 more of the key's characters, or a
/// tenant's key, `tenant@system`, its tenant a lower-case letter or a digit
/// and up to 240 more, its system a lower-case letter and up to 13 more.
fn is_key(key: &str) -> bool {
    match key.split_once('@') {
        None => is_part(key, MOST_KEY, false),
        Some((tenant, system)) => {
            is_part(tenant, MOST_TENANT, true) && is_part(system, MOST_SYSTEM, false)
        }
    }
}

/// Whether `part` is of at most `most` of a key's characters, a lower-case
/// letter first, or a digit where `digit_first` allows one: the letters
/// and the digits, `_`, `-`, `*` and `/`.
fn is_part(part: &str, most: usize, digit_first: bool) -> bool {
    let bytes = part.as_bytes();
    let first = bytes
        .first()
        .is_some_and(|first| first.is_ascii_lowercase() || (digit_first && first.is_ascii_digit()));
    first
        && bytes.len() <= most
        && bytes.iter().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || b"_-*/".contains(byte)
        })
}

/// Whether `value` is a value of a `tracestate`'s member: one to 256
/// printable characters of ASCII but `,` and `=`, the last of which is no
/// space.
fn is_value(value: &str) -> bool {
    let bytes = value.as_bytes();
    let printable = |byte: &u8| (b' '..=b'~').contains(byte) && *byte != b',' && *byte != b'=';
    bytes.len() <= MOST_VALUE
        && bytes.iter().all(printable)
        && bytes.last().is_some_and(|last| *last != b' ')
}

#[cfg(test)]
mod tests;
