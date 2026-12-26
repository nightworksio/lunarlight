//! A Moth application traced: a span for each request it answers and each
//! job it runs, through the core's watch, and the trace a handler takes as
//! an argument.

use std::convert::Infallible;
use std::fmt;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use http::Method;
use http::request::Parts;
use lunarlight_http::Http;
use lunarlight_moth::{App, Ended, Extract, Hold, Incoming, RequestId, Watch, Watching, Wiring};
use lunarlight_trace::{Kind, Span, SpanContext, Status, Tracer};

use crate::sending::Sending;

/// The methods HTTP's semantic conventions name; a request of any other is
/// named `_OTHER`, so that a client cannot fill a collector with names of
/// its own.
const KNOWN: [Method; 9] = [
    Method::CONNECT,
    Method::DELETE,
    Method::GET,
    Method::HEAD,
    Method::OPTIONS,
    Method::PATCH,
    Method::POST,
    Method::PUT,
    Method::TRACE,
];

/// An application traced by a [`Tracer`].
pub trait Traced {
    /// The application, with a span for each request it answers and each
    /// job it runs, begun as it begins and ended once it is answered or
    /// has run, and what the tracer holds sent through `http` once it has
    /// answered, where its host can do work that answers no one: what is
    /// due where the host goes on, and all of it where the host may stop.
    /// The tracer is kept beside it too, for its host to find by its type.
    ///
    /// `http` is the client the application's own requests go through, its
    /// host's, so a collector is reached as the egress policy allows.
    #[must_use]
    fn traced<H: Http + Send + 'static>(self, tracer: &Tracer, http: H) -> Self;
}

impl<C: Send + Sync + 'static, K: Hold> Traced for App<C, K> {
    fn traced<H: Http + Send + 'static>(self, tracer: &Tracer, http: H) -> Self {
        self.watch(Watched(tracer.clone()))
            .after(Sending::new(tracer.clone(), http))
            .extend(tracer.clone())
    }
}

/// What a tracer watches an application through.
pub(crate) struct Watched(pub(crate) Tracer);

/// A span of the kind `server` for each request, a child of the span its
/// `traceparent` names where the tracer carries a request's trace on, and
/// one of the kind `internal` for each job, the first of a trace of its
/// own.
///
/// A request's span is named by its method, and by its route's template
/// once one has answered it, never by its path, whose values may be a
/// credential no rule knows. It says its method, its route, its status and
/// its id, and is an error where its status is a fault of the
/// application's, a `5xx`. A job's span is named by the job, and is an
/// error, in the job's error's words, where it failed.
impl Watch for Watched {
    fn request(&self, request: &mut Parts, id: Option<&RequestId>) -> Option<Box<dyn Watching>> {
        let Self(tracer) = self;
        let headers = request
            .headers
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_bytes()));
        let parent = tracer.carried_on(headers);
        let known = KNOWN.contains(&request.method);
        let method = if known {
            request.method.as_str()
        } else {
            "HTTP"
        };
        let mut span = tracer.begin(method, Kind::Server, parent.as_ref())?;
        if known {
            span.set("http.request.method", method);
        } else {
            span.set("http.request.method", "_OTHER");
            span.set("http.request.method_original", request.method.as_str());
        }
        if let Some(id) = id {
            span.set("moth.request.id", id.as_str());
        }
        let trace = Trace(Some((tracer.clone(), span.context().clone())));
        request.extensions.insert(trace);
        let method = method.to_owned();
        Some(Box::new(Answering { span, method }))
    }

    fn job(&self, name: &str, due: SystemTime) -> Option<Box<dyn Watching>> {
        let mut span = self.0.begin(name, Kind::Internal, None)?;
        let due = due.duration_since(UNIX_EPOCH).unwrap_or_default();
        span.set("moth.job.name", name);
        span.set(
            "moth.job.due",
            i64::try_from(due.as_secs()).unwrap_or(i64::MAX),
        );
        Some(Box::new(Running(span)))
    }
}

/// The span of a request, until it is answered.
struct Answering {
    span: Span,
    method: String,
}

impl Watching for Answering {
    fn ended(self: Box<Self>, ended: &Ended<'_>) {
        let Self { mut span, method } = *self;
        if let Ended::Answered { status, route } = ended {
            if let Some(route) = route {
                span.name(&format!("{method} {}", route.as_str()));
                span.set("http.route", route.as_str());
            }
            span.set("http.response.status_code", status.as_u16());
            if status.is_server_error() {
                span.set("error.type", status.as_str());
                span.status(Status::Error(String::new()));
            }
        }
        span.end();
    }
}

/// The span of a job, until it has run.
struct Running(Span);

impl Watching for Running {
    fn ended(self: Box<Self>, ended: &Ended<'_>) {
        let Self(mut span) = *self;
        if let Ended::Failed { fault } = ended {
            span.status(Status::Error(fault.to_string()));
        }
        span.end();
    }
}

/// The trace a request is a part of, which a handler takes as an argument:
/// to begin a span of its own work, and to carry the trace on to the
/// requests it sends.
///
/// A request the application traces nothing of, as it has no tracer or
/// its host gave no random bytes, carries an empty trace, which begins no
/// span: a handler reads it alike either way.
#[derive(Clone, Default)]
pub struct Trace(Option<(Tracer, SpanContext)>);

impl Trace {
    /// The context of the request's span, where it has one: what a request
    /// the handler sends on carries, through
    /// [`SpanContext::carried_by`].
    #[must_use]
    pub fn context(&self) -> Option<&SpanContext> {
        self.0.as_ref().map(|(_, context)| context)
    }

    /// A span named `name`, of `kind`, begun now as a child of the
    /// request's; none where the request has no span, or the host gave no
    /// random bytes.
    #[must_use]
    pub fn span(&self, name: &str, kind: Kind) -> Option<Span> {
        let (tracer, context) = self.0.as_ref()?;
        tracer.begin(name, kind, Some(context))
    }
}

/// Its context, where it has one.
impl fmt::Debug for Trace {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Trace").field(&self.context()).finish()
    }
}

/// A handler takes the trace of its request, which is empty where the
/// request is traced by none. So it needs no tracer: a trace is sampled,
/// and most requests of a traced application have none either.
impl<C> Extract<C> for Trace {
    type Refused = Infallible;

    fn wiring() -> Wiring {
        Wiring::nothing()
    }

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, Infallible> {
        Ok(incoming
            .extensions()
            .get::<Self>()
            .cloned()
            .unwrap_or_default())
    }
}

#[cfg(test)]
mod tests;
