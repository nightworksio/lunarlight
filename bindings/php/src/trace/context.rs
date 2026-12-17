//! A span's context and what the services of its trace keep of their own,
//! as W3C Trace Context carries them.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::ZendHashTable;
use lunarlight_bridge::trace as bridge;
use serde_json::{Value, json};

use super::called;
use crate::bridged;

/// What the services of a trace keep of their own, each under a key of its
/// own, as a `tracestate` carries it. A value is another service's, so it
/// is behind a method.
#[php_class]
#[php(name = "Lunarlight\\Native\\Trace\\TraceState")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable))]
pub struct TraceState {
    members: Vec<(String, String)>,
}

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
        let read = called(bridge::tracestate(&Value::from(values).to_string()))?;
        let read: Value = bridged::typed(read)?;
        Ok(Self {
            members: members(&read),
        })
    }

    /// Each member, `[$key, $value]`, in order.
    pub fn members(&self) -> Vec<Vec<String>> {
        self.members
            .iter()
            .map(|(key, value)| vec![key.clone(), value.clone()])
            .collect()
    }

    /// The state as a `tracestate` carries it.
    pub fn __to_string(&self) -> String {
        written(&self.members)
    }
}

/// The members `read`, a context or a state the bridge answered, holds.
fn members(read: &Value) -> Vec<(String, String)> {
    let pairs = read.get("members").and_then(Value::as_array);
    pairs
        .into_iter()
        .flatten()
        .filter_map(|pair| {
            let [key, value] = [pair.get(0)?, pair.get(1)?].map(Value::as_str);
            Some((key?.to_owned(), value?.to_owned()))
        })
        .collect()
}

/// `members` as a `tracestate` carries them.
fn written(members: &[(String, String)]) -> String {
    let members: Vec<String> = members
        .iter()
        .map(|(key, value)| format!("{key}={value}"))
        .collect();
    members.join(",")
}

/// Where a span stands: the trace it is a part of, its own id, whether the
/// trace is sampled, whether it is another service's, read from a request,
/// and what the services of the trace keep of their own.
#[php_class]
#[php(name = "Lunarlight\\Native\\Trace\\SpanContext")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable))]
pub struct SpanContext {
    trace_id: String,
    span_id: String,
    sampled: bool,
    remote: bool,
    members: Vec<(String, String)>,
}

#[php_impl]
impl SpanContext {
    /// The header a trace is carried on in.
    const TRACEPARENT: &str = "traceparent";

    /// The header that carries what the services of a trace keep of their
    /// own.
    const TRACESTATE: &str = "tracestate";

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
        let read: Value = bridged::typed(called(bridge::traceparent(traceparent))?)?;
        let text = |name: &str| read.get(name).and_then(Value::as_str).map(str::to_owned);
        Ok(Self {
            trace_id: text("trace_id").unwrap_or_default(),
            span_id: text("parent_id").unwrap_or_default(),
            sampled: read
                .get("sampled")
                .and_then(Value::as_bool)
                .unwrap_or_default(),
            remote: true,
            members: Vec::new(),
        })
    }

    /// The context a request was sent with, its headers `[$name => $value]`,
    /// `[$name => [$value, …]]` or `[[$name, $value], …]`, or `null` where it
    /// carries no `traceparent`, more than one, or one that cannot be read.
    ///
    /// # Errors
    ///
    /// A `TypeError` for a header that is no name and string.
    pub fn received(headers: &ZendHashTable) -> Result<Option<Self>, PhpException> {
        let read = called(bridge::received(&super::headers(headers)?))?;
        context(&read)
    }

    /// The same context, holding `state`.
    pub fn with_state(&self, state: &TraceState) -> Self {
        Self {
            members: state.members.clone(),
            ..self.copy()
        }
    }

    /// The trace it is a part of, as 32 hexadecimal digits.
    #[php(getter)]
    pub fn get_trace_id(&self) -> String {
        self.trace_id.clone()
    }

    /// Its own id, as 16 hexadecimal digits.
    #[php(getter)]
    pub fn get_span_id(&self) -> String {
        self.span_id.clone()
    }

    /// Whether its trace is sampled.
    #[php(getter)]
    pub fn get_sampled(&self) -> bool {
        self.sampled
    }

    /// Whether it is another service's, read from a request.
    #[php(getter)]
    pub fn get_remote(&self) -> bool {
        self.remote
    }

    /// What the services of its trace keep of their own.
    pub fn state(&self) -> TraceState {
        TraceState {
            members: self.members.clone(),
        }
    }

    /// Its `traceparent`, of version `00`.
    pub fn traceparent(&self) -> String {
        let flags = if self.sampled { "01" } else { "00" };
        format!("00-{}-{}-{flags}", self.trace_id, self.span_id)
    }

    /// The headers a request carries it on to the service it is sent to in,
    /// `[[$name, $value], …]`: its `traceparent`, and its `tracestate` where
    /// it holds a member.
    ///
    /// # Errors
    ///
    /// None in practice: the bridge reads the context it wrote.
    pub fn carried(&self) -> Result<Vec<Vec<String>>, PhpException> {
        let carried = called(bridge::carried(&self.handed().to_string()))?;
        bridged::typed(carried)
    }
}

impl SpanContext {
    /// The context as the bridge reads one back.
    pub(crate) fn handed(&self) -> Value {
        json!({
            "traceparent": self.traceparent(),
            "tracestate": written(&self.members),
            "remote": self.remote,
        })
    }

    fn copy(&self) -> Self {
        Self {
            trace_id: self.trace_id.clone(),
            span_id: self.span_id.clone(),
            sampled: self.sampled,
            remote: self.remote,
            members: self.members.clone(),
        }
    }

    /// The context the bridge wrote as `read`.
    fn of(read: &Value) -> Self {
        let text = |name: &str| read.get(name).and_then(Value::as_str).map(str::to_owned);
        let flag = |name: &str| read.get(name).and_then(Value::as_bool).unwrap_or_default();
        Self {
            trace_id: text("trace_id").unwrap_or_default(),
            span_id: text("span_id").unwrap_or_default(),
            sampled: flag("sampled"),
            remote: flag("remote"),
            members: members(read),
        }
    }
}

/// The context the bridge answered as `read`, which is `null` for none.
pub(super) fn context(read: &str) -> Result<Option<SpanContext>, PhpException> {
    let read: Value = bridged::typed(read)?;
    Ok((!read.is_null()).then(|| SpanContext::of(&read)))
}
