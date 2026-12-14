//! Why an invocation has no answer, as Lambda takes it.

use std::fmt;

use lunarlight_json::quoted;

use crate::error::RuntimeError;

/// Why an invocation has no answer: a kind and a message, which Lambda
/// hands to whoever invoked the function, in place of an answer, as the
/// `errorType` and the `errorMessage` of a JSON object.
///
/// Lambda takes any kind, and asks for the form `Category.Reason`, as its
/// own `Runtime.NoSuchHandler` is written. The kinds this crate gives are
/// its associated constants. The invoker reads the message, so it names
/// nothing it should not see.
///
/// It is an answer, not an error of this crate's: its kind is whatever the
/// function chose, so it is no `std::error::Error`, whose kinds a caller
/// matches on, and a function maps its own errors into one.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Failure {
    kind: String,
    message: String,
}

impl Failure {
    /// The kind of an event that is no HTTP request of payload 2.0, given
    /// to a [`Served`](crate::Served) that hands no other event on.
    pub const UNHANDLED_EVENT: &'static str = "Runtime.UnhandledEvent";
    /// The kind of an event that could not be read as JSON, or as an HTTP
    /// request of payload 2.0 that Lambda would write.
    pub const UNREADABLE_EVENT: &'static str = "Runtime.UnreadableEvent";
    /// The kind of an invocation the runtime API handed over that could
    /// not be read: its event too long, or its deadline no moment.
    pub const UNREADABLE_INVOCATION: &'static str = "Runtime.UnreadableInvocation";
    /// The kind of a response that cannot be written as payload 2.0: its
    /// status is not one Lambda answers with.
    pub const UNWRITABLE_RESPONSE: &'static str = "Runtime.UnwritableResponse";
    /// The kind of an answer the runtime API refused, too large say, whose
    /// invocation then fails with this in its place.
    pub const REFUSED_ANSWER: &'static str = "Runtime.RefusedAnswer";

    /// A failure of the kind `kind`, saying `message`.
    #[must_use]
    pub fn new(kind: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            kind: kind.into(),
            message: message.into(),
        }
    }

    /// The invocation that could not be read for `error`.
    #[must_use]
    pub fn unreadable(error: RuntimeError) -> Self {
        Self::new(Self::UNREADABLE_INVOCATION, error.to_string())
    }

    /// The answer the runtime API refused with `status`.
    #[must_use]
    pub fn refused(status: u16) -> Self {
        Self::new(
            Self::REFUSED_ANSWER,
            format!("the runtime API refused the function's answer with {status}"),
        )
    }

    /// Its kind, Lambda's `errorType`.
    #[must_use]
    pub fn kind(&self) -> &str {
        &self.kind
    }

    /// Its message, Lambda's `errorMessage`.
    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }

    /// The JSON object Lambda takes it as: `errorMessage`, then
    /// `errorType`, each written as `json` writes a string.
    #[must_use]
    pub fn written(&self) -> String {
        format!(
            "{{\"errorMessage\":{},\"errorType\":{}}}",
            quoted(&self.message),
            quoted(&self.kind)
        )
    }
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.kind, self.message)
    }
}

#[cfg(test)]
mod tests;
