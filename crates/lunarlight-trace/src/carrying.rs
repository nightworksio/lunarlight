//! A client that carries a trace on to every request it sends.

use std::fmt;
use std::future::Future;

use lunarlight_http::trace_context::SpanContext;
use lunarlight_http::{Http, HttpError, Request, Response};

/// A client of the `lunarlight_http::Http` port that carries a span's
/// trace on to every request it sends, by its `traceparent` and its
/// `tracestate` as W3C Trace Context has it, in place of any the request
/// carried: so the service a request reaches continues the trace of the
/// work that sent it.
///
/// It wraps any client, an egress policy's among them, so no client needs
/// to know of a trace; one that carries none sends each request as it is.
pub struct Carrying<H> {
    http: H,
    context: Option<SpanContext>,
}

impl<H> Carrying<H> {
    /// `http`, carrying on the trace `context` stands in, where there is
    /// one.
    #[must_use]
    pub fn new(http: H, context: Option<&SpanContext>) -> Self {
        Self {
            http,
            context: context.cloned(),
        }
    }

    /// The trace it carries on, where it carries one.
    #[must_use]
    pub const fn context(&self) -> Option<&SpanContext> {
        self.context.as_ref()
    }
}

impl<H: Http> Http for Carrying<H> {
    fn send(&self, request: Request) -> impl Future<Output = Result<Response, HttpError>> + Send {
        let request = match &self.context {
            Some(context) => context.carried_by(request),
            None => request,
        };
        self.http.send(request)
    }
}

/// The trace it carries on: the client is its own to show.
impl<H> fmt::Debug for Carrying<H> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Carrying")
            .field("context", &self.context)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests;
