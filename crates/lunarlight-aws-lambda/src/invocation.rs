//! An invocation, as the runtime API hands one over.

use std::fmt;

use jiff::Timestamp;

/// The id Lambda gives an invocation, which the requests that answer it
/// name in their path.
///
/// Lambda's ids are UUIDs. One is held only where it is made of the
/// characters a path carries as they are, so no id leads a request
/// anywhere but to its own invocation.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RequestId(String);

impl RequestId {
    /// `id`, where it is not empty, holds nothing but ASCII letters,
    /// digits, `-`, `.`, `_` and `~`, the characters RFC 3986 leaves
    /// unreserved, and is not made of dots alone, as `.` and `..` are the
    /// segments a client takes out of a path; nothing otherwise.
    #[must_use]
    pub fn new(id: &str) -> Option<Self> {
        let unreserved = |byte: u8| byte.is_ascii_alphanumeric() || b"-._~".contains(&byte);
        let dots = id.bytes().all(|byte| byte == b'.');
        (!dots && id.bytes().all(unreserved)).then(|| Self(id.to_owned()))
    }

    /// The id, as Lambda wrote it.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for RequestId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// What Lambda says of an invocation beside its event, from the headers of
/// the runtime API's answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Context {
    pub(crate) id: RequestId,
    pub(crate) deadline: Option<Timestamp>,
    pub(crate) function_arn: Option<String>,
    pub(crate) trace_id: Option<String>,
}

impl Context {
    /// A context of the invocation `id`, with nothing else said: for a
    /// function's test, which hands its own.
    #[must_use]
    pub const fn new(id: RequestId) -> Self {
        Self {
            id,
            deadline: None,
            function_arn: None,
            trace_id: None,
        }
    }

    /// The context, with the deadline `deadline`.
    #[must_use]
    pub const fn with_deadline(mut self, deadline: Timestamp) -> Self {
        self.deadline = Some(deadline);
        self
    }

    /// The id of the invocation, `Lambda-Runtime-Aws-Request-Id`.
    #[must_use]
    pub const fn id(&self) -> &RequestId {
        &self.id
    }

    /// When Lambda stops the function, `Lambda-Runtime-Deadline-Ms`: a
    /// function that does work after its answer, or calls a service that
    /// may be slow, measures what is left against it.
    #[must_use]
    pub const fn deadline(&self) -> Option<Timestamp> {
        self.deadline
    }

    /// The ARN the function was invoked by, with its version or alias
    /// where the invoker named one: `Lambda-Runtime-Invoked-Function-Arn`.
    #[must_use]
    pub fn function_arn(&self) -> Option<&str> {
        self.function_arn.as_deref()
    }

    /// The X-Ray trace header, `Lambda-Runtime-Trace-Id`, for a function
    /// that traces its work.
    #[must_use]
    pub fn trace_id(&self) -> Option<&str> {
        self.trace_id.as_deref()
    }
}

/// One invocation: its context, and its event as the invoker sent it.
///
/// The event is what the invoker sent, so it may carry a credential, a
/// request's `Authorization` say. Its `Debug` shows it by its length alone.
#[derive(Clone, PartialEq, Eq)]
pub struct Invocation {
    context: Context,
    event: Vec<u8>,
}

impl Invocation {
    /// The invocation of `event` in `context`: for a function's test, which
    /// hands its own.
    #[must_use]
    pub fn new(context: Context, event: impl Into<Vec<u8>>) -> Self {
        Self {
            context,
            event: event.into(),
        }
    }

    /// What Lambda says of it.
    #[must_use]
    pub const fn context(&self) -> &Context {
        &self.context
    }

    /// The event, the bytes of a JSON document.
    #[must_use]
    pub fn event(&self) -> &[u8] {
        &self.event
    }

    /// Its context and its event, apart.
    #[must_use]
    pub fn into_parts(self) -> (Context, Vec<u8>) {
        (self.context, self.event)
    }
}

impl fmt::Debug for Invocation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Invocation")
            .field("context", &self.context)
            .field(
                "event",
                &format_args!(
                    "{} {}",
                    self.event.len(),
                    if self.event.len() == 1 {
                        "byte"
                    } else {
                        "bytes"
                    }
                ),
            )
            .finish()
    }
}

#[cfg(test)]
mod tests;
