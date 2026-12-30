//! A span's context and what the services of its trace keep of their own,
//! as W3C Trace Context carries them.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::ZendHashTable;

use super::{TraceStateError, TraceparentError};

/// What the services of a trace keep of their own, each under a key of its
/// own, as a `tracestate` carries it. A value is another service's, so it
/// is behind a method.
#[php_class]
#[php(name = "Lunarlight\\Trace\\TraceState")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct TraceState(lunarlight_trace::TraceState);

#[php_impl]
impl TraceState {
    /// The most members a `tracestate` holds.
    const MOST_MEMBERS: i64 = 32;

    /// The state the values of each `tracestate` header say, in order.
    ///
    /// # Errors
    ///
    /// A `TraceStateError` where a member cannot be read, a key is given
    /// twice, or there are more than `MOST_MEMBERS`.
    pub fn read(values: Vec<String>) -> Result<Self, PhpException> {
        let values = values.into_boxed_slice();
        let read = lunarlight_trace::TraceState::read(values.iter().map(String::as_str));
        read.map(Self).map_err(TraceStateError::thrown)
    }

    /// Each member, `[$key, $value]`, in order.
    pub fn members(&self) -> Vec<Vec<String>> {
        members(&self.0)
    }

    /// The state as a `tracestate` carries it.
    pub fn __to_string(&self) -> String {
        self.0.to_string()
    }
}

/// Each member of `state`, `[$key, $value]`, in order.
fn members(state: &lunarlight_trace::TraceState) -> Vec<Vec<String>> {
    state
        .members()
        .map(|(key, value)| vec![key.to_owned(), value.to_owned()])
        .collect()
}

/// Where a span stands: the trace it is a part of, its own id, whether the
/// trace is sampled, whether it is another service's, read from a request,
/// and what the services of the trace keep of their own.
#[php_class]
#[php(name = "Lunarlight\\Trace\\SpanContext")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct SpanContext(lunarlight_trace::SpanContext);

#[php_impl]
impl SpanContext {
    /// The header a trace is carried on in.
    const TRACEPARENT: &str = lunarlight_trace::TRACEPARENT;

    /// The header that carries what the services of a trace keep of their
    /// own.
    const TRACESTATE: &str = lunarlight_trace::TRACESTATE;

    /// The context a `traceparent` says, another service's: the space and
    /// the tab around it are passed over.
    ///
    /// # Errors
    ///
    /// A `TraceparentError` of its kind, where it is not of the form W3C
    /// Trace Context writes it in, is of the version `ff`, is of version
    /// `00` with more after its flags, or names a trace or a parent that
    /// is all zero.
    pub fn read(traceparent: &str) -> Result<Self, PhpException> {
        let read = lunarlight_trace::read_traceparent(traceparent);
        read.map(Self).map_err(TraceparentError::thrown)
    }

    /// The context a request was sent with, its headers `[$name => $value]`,
    /// `[$name => [$value, …]]` or `[[$name, $value], …]`, or `null` where it
    /// carries no `traceparent`, more than one, or one that cannot be read.
    ///
    /// # Errors
    ///
    /// A `TypeError` for a header that is no name and string.
    pub fn received(headers: &ZendHashTable) -> Result<Option<Self>, PhpException> {
        let headers = super::headers(headers)?;
        Ok(lunarlight_trace::SpanContext::received(headers).map(Self))
    }

    /// The same context, holding `state`.
    pub fn with_state(&self, state: &TraceState) -> Self {
        Self(self.0.clone().with_state(state.0.clone()))
    }

    /// The trace it is a part of, as 32 hexadecimal digits.
    #[php(getter)]
    pub fn get_trace_id(&self) -> String {
        self.0.trace_id().to_string()
    }

    /// Its own id, as 16 hexadecimal digits.
    #[php(getter)]
    pub fn get_span_id(&self) -> String {
        self.0.span_id().to_string()
    }

    /// Whether its trace is sampled.
    #[php(getter)]
    pub fn get_sampled(&self) -> bool {
        self.0.is_sampled()
    }

    /// Whether it is another service's, read from a request.
    #[php(getter)]
    pub fn get_remote(&self) -> bool {
        self.0.is_remote()
    }

    /// What the services of its trace keep of their own.
    pub fn state(&self) -> TraceState {
        TraceState(self.0.state().clone())
    }

    /// Its `traceparent`, of version `00`.
    pub fn traceparent(&self) -> String {
        self.0.traceparent()
    }

    /// The headers a request carries it on to the service it is sent to in,
    /// `[[$name, $value], …]`: its `traceparent`, and its `tracestate` where
    /// it holds a member.
    pub fn carried(&self) -> Vec<Vec<String>> {
        let mut headers = vec![vec![
            lunarlight_trace::TRACEPARENT.to_owned(),
            self.0.traceparent(),
        ]];
        if !self.0.state().is_empty() {
            headers.push(vec![
                lunarlight_trace::TRACESTATE.to_owned(),
                self.0.state().to_string(),
            ]);
        }
        headers
    }
}

impl SpanContext {
    /// The context `context` of the crate's.
    pub(super) const fn of(context: lunarlight_trace::SpanContext) -> Self {
        Self(context)
    }

    /// The crate's context.
    pub(super) const fn engine(&self) -> &lunarlight_trace::SpanContext {
        &self.0
    }
}
