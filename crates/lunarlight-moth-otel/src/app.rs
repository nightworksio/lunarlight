//! What an application gains with OpenTelemetry: its spans, how long each
//! request took, its log as records, and its meter answered to a scrape.

use lunarlight_clock::Clock;
use lunarlight_http::Http;
use lunarlight_http::proxy::Range;
use lunarlight_moth::{App, Extract, Hold, RouteError};
use lunarlight_trace::{Logger, Meter, Tracer};

use crate::{metered, moth, recorded, scraped};

/// An application observed through OpenTelemetry.
///
/// It is a trait of its own, so that the core names no feature crate; it is
/// over the application's context, `C`, as the guard of a scrape is an
/// extractor of it. Each method is a part an application takes or leaves.
pub trait AppOtel<C>: Sized {
    /// The application, with a span for each request it answers and each
    /// job it runs, begun as it begins and ended once it is answered or
    /// has run, and what the tracer holds sent through `http` once it has
    /// answered, where its host can do work that answers no one: what is
    /// due where the host goes on, and all of it where the host may stop.
    ///
    /// `http` is the client the application's own requests go through, its
    /// host's, so a collector is reached as the egress policy allows.
    ///
    /// Each request's trace begins here, whatever `traceparent` it arrives
    /// with: a client says which trace it is a part of and whether it is
    /// sampled, so one would choose its own trace id, join its spans to
    /// another trace, or hide its requests from tracing by saying they are
    /// not sampled. An application whose callers are services of its own
    /// takes [`traced_trusting`](Self::traced_trusting).
    #[must_use]
    fn traced<H: Http + Send + 'static>(self, tracer: &Tracer, http: H) -> Self;

    /// The same, carrying on the trace of a request whose client is in one
    /// of `trusted`, as its host or the application's trusted proxies name
    /// it, where the tracer carries a request's trace on: for a service
    /// behind another of its own, whose spans join the caller's.
    ///
    /// A request of any other client, or of one its host named none of,
    /// begins a trace of its own, as [`traced`](Self::traced) says.
    #[must_use]
    fn traced_trusting<H: Http + Send + 'static>(
        self,
        tracer: &Tracer,
        http: H,
        trusted: &[Range],
    ) -> Self;

    /// The application, recording how long each request it answers took,
    /// from its beginning to its answer, read on `clock`, the host's, in
    /// seconds in the histogram [`DURATION`](crate::DURATION) of `meter`,
    /// whose buckets are those the semantic conventions give it. Each is
    /// told by its method, its route's template where a route answered it,
    /// and its status; never by its path, whose values may be a credential
    /// no rule knows.
    #[must_use]
    fn metered(self, meter: &Meter, clock: impl Clock + Send + 'static) -> Self;

    /// The application, handing each line of its log to `logger` beside the
    /// sinks it has, and sending what the logger holds through `http` once
    /// it has answered, as [`traced`](Self::traced) sends a tracer's spans.
    ///
    /// A record says what the line does: its text as the body, its level as
    /// the severity, its request's id and its fields as attributes, and the
    /// trace and the span it was written in, where the application is traced
    /// too, so that a backend shows a request's lines beside its spans.
    ///
    /// A line waits for no collector. It is kept in the logger's queue of a
    /// bounded length, and lost where that is full or its collector did not
    /// take it, each counted in the logger's counts. So an application that
    /// must not lose a line writes it to its host's own log as well.
    #[must_use]
    fn recorded<H: Http + Send + 'static>(self, logger: &Logger, http: H) -> Self;

    /// The application, with a `GET` of `template` that answers every
    /// metric of `meter` as Prometheus' text exposition, version 0.0.4, to
    /// a request the guard `G` lets past: `200`, of the type a scrape asks
    /// for, which no cache keeps, as a scrape asks what is counted now.
    /// `/metrics` is the usual path.
    ///
    /// `G` is an extractor the application chooses, such as a bearer token
    /// of its scraper's, and a request it refuses is answered with its
    /// refusal and reads nothing: the metrics name the application's
    /// routes and how much each is asked, so there is no form of this
    /// route without a guard, as there is none of doctor's report. A
    /// scraper that is let in by where it is, such as an orchestrator on a
    /// network of its own, is a guard of the application's that says so.
    ///
    /// The text is counted from when the meter started, whatever its
    /// temporality, so a scrape takes nothing from an export to a
    /// collector and starts no interval of a meter whose points are delta.
    /// Each attribute passed through the meter's redactor as it was
    /// recorded.
    ///
    /// # Errors
    ///
    /// As `App::route` says.
    fn prometheus<G>(self, template: &str, meter: &Meter) -> Result<Self, RouteError>
    where
        G: Extract<C> + 'static;
}

impl<C: Send + Sync + 'static, K: Hold> AppOtel<C> for App<C, K> {
    fn traced<H: Http + Send + 'static>(self, tracer: &Tracer, http: H) -> Self {
        moth::traced(self, tracer, http, Vec::new())
    }

    fn traced_trusting<H: Http + Send + 'static>(
        self,
        tracer: &Tracer,
        http: H,
        trusted: &[Range],
    ) -> Self {
        moth::traced(self, tracer, http, trusted.to_vec())
    }

    fn metered(self, meter: &Meter, clock: impl Clock + Send + 'static) -> Self {
        metered::metered(self, meter, clock)
    }

    fn recorded<H: Http + Send + 'static>(self, logger: &Logger, http: H) -> Self {
        recorded::recorded(self, logger, http)
    }

    fn prometheus<G>(self, template: &str, meter: &Meter) -> Result<Self, RouteError>
    where
        G: Extract<C> + 'static,
    {
        scraped::prometheus::<C, K, G>(self, template, meter)
    }
}
