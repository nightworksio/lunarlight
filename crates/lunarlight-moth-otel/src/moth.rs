//! A Moth application traced: a span for each request it answers and each
//! job it runs, through the core's watch, and the trace a handler takes as
//! an argument.

use std::convert::Infallible;
use std::fmt;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use http::request::Parts;
use lunarlight_http::Http;
use lunarlight_http::proxy::Range;
use lunarlight_moth::{
    App, Ended, Extract, Hold, Incoming, Peer, RequestId, Watch, Watching, Wiring, method_name,
};
use lunarlight_trace::{Kind, Span, SpanContext, Status, Tracer};

use crate::sending::Sending;

/// The application, with a span for each request it answers and each job it
/// runs, a request's trace carried on where its client is in one of
/// `trusted`, and what `tracer` holds sent through `http` once it has
/// answered: what [`AppOtel::traced`](crate::AppOtel::traced) and
/// [`AppOtel::traced_trusting`](crate::AppOtel::traced_trusting) do.
pub(crate) fn traced<C, K, H>(
    app: App<C, K>,
    tracer: &Tracer,
    http: H,
    trusted: Vec<Range>,
) -> App<C, K>
where
    C: Send + Sync + 'static,
    K: Hold,
    H: Http + Send + 'static,
{
    let watched = Watched {
        tracer: tracer.clone(),
        trusted,
    };
    app.watch(watched).after(Sending::new(tracer.clone(), http))
}

/// What a tracer watches an application through, and the clients whose
/// requests' traces it carries on.
pub(crate) struct Watched {
    pub(crate) tracer: Tracer,
    pub(crate) trusted: Vec<Range>,
}

impl Watched {
    /// Whether the client of `request` is one whose trace is carried on:
    /// one its host named, in a range the application trusts.
    fn trusts(&self, request: &Parts) -> bool {
        let peer = Peer::of(request);
        peer.is_some_and(|peer| {
            self.trusted
                .iter()
                .any(|range| range.contains(peer.address()))
        })
    }
}

/// A span of the kind `server` for each request, a child of the span its
/// `traceparent` names where its client is trusted and the tracer carries a
/// request's trace on, and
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
        let tracer = &self.tracer;
        let headers = request
            .headers
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_bytes()));
        // A client says which trace its request is a part of, and whether
        // it is sampled, so one the application does not trust would choose
        // its own trace id, or hide its requests from tracing.
        let parent = self
            .trusts(request)
            .then(|| tracer.carried_on(headers))
            .flatten();
        let told = method_name(&request.method);
        let known = told == request.method.as_str();
        let method = if known { told } else { "HTTP" };
        let mut span = tracer.begin(method, Kind::Server, parent.as_ref())?;
        span.set("http.request.method", told);
        if !known {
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
        let mut span = self.tracer.begin(name, Kind::Internal, None)?;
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
    fn context(&self) -> Option<SpanContext> {
        Some(self.span.context().clone())
    }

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
    fn context(&self) -> Option<SpanContext> {
        Some(self.0.context().clone())
    }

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
