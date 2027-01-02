//! Traces, metrics and logs.

use std::time::Duration;

use lunarlight_bridge::{Failure as Failed, trace};
use serde::Serialize;
use serde_json::json;

use crate::Component;
use crate::bindings::exports::nightworksio::lunarlight::redact::RedactorBorrow;
use crate::bindings::exports::nightworksio::lunarlight::secret::{SecretBorrow, Text};
use crate::bindings::exports::nightworksio::lunarlight::time::Instant;
use crate::bindings::exports::nightworksio::lunarlight::trace::{
    Attribute, Batch, Begun, Context, Counter, Counts, Emitted, Encoding, Endpoint, EndpointBorrow,
    ExportFailure, ExportRefusal, Failure, Guest, GuestBatch, GuestCounter, GuestEndpoint,
    GuestHistogram, GuestLogger, GuestMeter, GuestSpan, GuestTracer, Handed, Histogram, Lasting,
    Logger, Meter, Parent, Refusal, Request as Sending, Response, Service, Signal, Span,
    SpanStatus, State, Temporality, Tracer, Unanswered,
};
use crate::crossing::{
    Request, answered, answered_with, counted, instant, kind, length, listed, quiet,
};
use crate::redact::Ruled;

refused!(Failure, Refusal);

impl From<Failed> for ExportFailure {
    fn from(failure: Failed) -> Self {
        let lost = failure.detail.contains_key("records");
        let about = lost.then(|| failure.detail.clone().into());
        Self {
            kind: kind(&failure, about, ExportRefusal::Other),
            said: crate::said::of(&failure),
            message: failure.message,
        }
    }
}

/// `value` as the JSON the bridge reads.
fn text(value: &impl Serialize) -> Result<String, Failed> {
    Request::of(value).map(|request| request.text())
}

/// What the collector answered, as the bridge reads it, and its body.
fn settled(answer: Result<Response, Unanswered>) -> (String, Vec<u8>) {
    match answer {
        Ok(Response {
            status,
            headers,
            body,
        }) => (
            json!({ "status": status, "headers": headers }).to_string(),
            body,
        ),
        Err(unanswered) => (json!({ "unanswered": unanswered }).to_string(), Vec::new()),
    }
}

/// A collector's address.
pub struct Address(trace::Endpoint);

/// An endpoint as the bridge reads one.
#[derive(Serialize)]
struct Addressed<'a> {
    encoding: &'static str,
    signal: Option<Signal>,
    url: Text<'a>,
    headers: Vec<(String, SecretBorrow<'a>)>,
}

impl GuestEndpoint for Address {
    fn new(
        encoding: Encoding,
        url: Text<'_>,
        headers: Vec<(String, SecretBorrow<'_>)>,
    ) -> Result<Endpoint, Failure> {
        let (encoding, signal) = match encoding {
            Encoding::Json => ("json", None),
            Encoding::Protobuf => ("protobuf", None),
            Encoding::Grpc(signal) => ("grpc", Some(signal)),
        };
        let request = Request::of(&Addressed {
            encoding,
            signal,
            url,
            headers,
        })?;
        let endpoint = trace::Endpoint::new(&request.text(), &request.secrets())?;
        Ok(Endpoint::new(Self(endpoint)))
    }

    fn host(&self) -> String {
        self.0.host().to_owned()
    }
}

/// Records taken.
pub struct Taken(trace::Export);

/// `export` as a handle.
fn batch(export: trace::Export) -> Batch {
    Batch::new(Taken(export))
}

impl GuestBatch for Taken {
    fn signal(&self) -> Signal {
        match self.0.signal() {
            "metrics" => Signal::Metrics,
            "logs" => Signal::Logs,
            _ => Signal::Traces,
        }
    }

    fn records(&self) -> u32 {
        counted(self.0.records())
    }

    fn request(&self) -> Result<Sending, Failure> {
        // An address that cannot be read is none a client sends to.
        Ok(answered_with(&self.0.request(), self.0.secrets())?)
    }

    fn body(&self) -> Vec<u8> {
        self.0.body().to_vec()
    }

    fn host(&self) -> String {
        self.0.host().to_owned()
    }
}

/// A tracer.
pub struct Tracing(trace::Tracer);

impl GuestTracer for Tracing {
    fn new(
        service: Service,
        restarting: bool,
        endpoint: EndpointBorrow<'_>,
        redactor: RedactorBorrow<'_>,
    ) -> Result<Tracer, Failure> {
        let described = Request::of(&service)?.with("restarting", restarting).text();
        let (endpoint, redactor) = (endpoint.get::<Address>(), redactor.get::<Ruled>());
        let tracer = trace::Tracer::new(&described, &endpoint.0, &redactor.0)?;
        Ok(Tracer::new(Self(tracer)))
    }

    fn begin(&self, begun: Begun, random: Vec<u8>, now: Instant) -> Result<Option<Span>, Failure> {
        let span = self.0.begin(&text(&begun)?, &random, instant(now)?)?;
        Ok(span.map(|span| Span::new(Working(span))))
    }

    fn carried_on(&self, headers: Vec<(String, String)>) -> Result<Option<Context>, Failure> {
        Ok(answered(&self.0.carried_on(&listed(&headers))?)?)
    }

    fn counts(&self) -> Result<Counts, Failure> {
        Ok(answered(&self.0.counts())?)
    }

    fn pending(&self) -> u32 {
        counted(self.0.pending())
    }

    fn due(&self, now: Instant) -> Result<bool, Failure> {
        Ok(self.0.due(instant(now)?))
    }

    fn take(&self) -> Option<Batch> {
        self.0.take().map(batch)
    }

    fn settle(
        &self,
        records: u32,
        answer: Result<Response, Unanswered>,
    ) -> Result<u32, ExportFailure> {
        let (answer, body) = settled(answer);
        Ok(counted(self.0.settle(length(records), &answer, &body)?))
    }
}

/// A span.
pub struct Working(trace::Span);

impl GuestSpan for Working {
    fn context(&self) -> Result<Context, Failure> {
        Ok(answered(&self.0.context())?)
    }

    fn is_recording(&self) -> bool {
        self.0.is_recording()
    }

    fn name(&self, name: String) {
        self.0.name(&name);
    }

    fn set(&self, attributes: Vec<Attribute>) -> Result<(), Failure> {
        Ok(self.0.set(&text(&attributes)?)?)
    }

    fn status(&self, status: SpanStatus) -> Result<(), Failure> {
        Ok(self.0.status(&text(&status)?)?)
    }

    fn end(&self, lasted: Lasting) {
        // More nanoseconds than a second has are carried over.
        let nanoseconds = Duration::from_nanos(lasted.nanoseconds.into());
        let seconds = Duration::from_secs(lasted.seconds);
        self.0.end(seconds.saturating_add(nanoseconds));
    }
}

/// A meter.
pub struct Metering(trace::Meter);

impl GuestMeter for Metering {
    fn new(
        service: Service,
        temporality: Temporality,
        redactor: RedactorBorrow<'_>,
        now: Instant,
    ) -> Result<Meter, Failure> {
        let described = Request::of(&service)?.with("temporality", json!(temporality));
        let redactor = redactor.get::<Ruled>();
        let meter = trace::Meter::new(&described.text(), &redactor.0, instant(now)?)?;
        Ok(Meter::new(Self(meter)))
    }

    fn counter(&self, name: String, description: String, unit: String) -> Counter {
        Counter::new(Counting(self.0.counter(&name, &description, &unit)))
    }

    fn histogram(
        &self,
        name: String,
        description: String,
        unit: String,
        bounds: Option<Vec<f64>>,
    ) -> Result<Histogram, Failure> {
        let bounds = json!(bounds).to_string();
        let histogram = self.0.histogram(&name, &description, &unit, &bounds)?;
        Ok(Histogram::new(Measuring(histogram)))
    }

    fn take(&self, endpoint: EndpointBorrow<'_>, now: Instant) -> Result<Option<Batch>, Failure> {
        let (endpoint, now) = (endpoint.get::<Address>(), instant(now)?);
        Ok(self.0.take(&endpoint.0, now).map(batch))
    }

    fn settle(
        &self,
        records: u32,
        answer: Result<Response, Unanswered>,
    ) -> Result<u32, ExportFailure> {
        let (answer, body) = settled(answer);
        Ok(counted(self.0.settle(length(records), &answer, &body)?))
    }

    fn counts(&self) -> Result<Counts, Failure> {
        Ok(answered(&self.0.counts())?)
    }

    fn prometheus(&self, now: Instant) -> Result<String, Failure> {
        Ok(self.0.prometheus(instant(now)?))
    }
}

/// A counter.
pub struct Counting(trace::Counter);

impl GuestCounter for Counting {
    fn add(&self, value: u64, attributes: Vec<Attribute>) -> Result<(), Failure> {
        Ok(self.0.add(value, &text(&attributes)?)?)
    }
}

/// A histogram.
pub struct Measuring(trace::Histogram);

impl GuestHistogram for Measuring {
    fn record(&self, value: f64, attributes: Vec<Attribute>) -> Result<(), Failure> {
        Ok(self.0.record(value, &text(&attributes)?)?)
    }
}

/// A logger.
pub struct Logging(trace::Logger);

impl GuestLogger for Logging {
    fn new(
        service: Service,
        endpoint: EndpointBorrow<'_>,
        redactor: RedactorBorrow<'_>,
    ) -> Result<Logger, Failure> {
        let (endpoint, redactor) = (endpoint.get::<Address>(), redactor.get::<Ruled>());
        let logger = trace::Logger::new(&text(&service)?, &endpoint.0, &redactor.0)?;
        Ok(Logger::new(Self(logger)))
    }

    fn emit(&self, emitted: Emitted, now: Instant) -> Result<(), Failure> {
        Ok(self.0.emit(&text(&emitted)?, instant(now)?)?)
    }

    fn counts(&self) -> Result<Counts, Failure> {
        Ok(answered(&self.0.counts())?)
    }

    fn pending(&self) -> u32 {
        counted(self.0.pending())
    }

    fn due(&self, now: Instant) -> Result<bool, Failure> {
        Ok(self.0.due(instant(now)?))
    }

    fn take(&self) -> Option<Batch> {
        self.0.take().map(batch)
    }

    fn settle(
        &self,
        records: u32,
        answer: Result<Response, Unanswered>,
    ) -> Result<u32, ExportFailure> {
        let (answer, body) = settled(answer);
        Ok(counted(self.0.settle(length(records), &answer, &body)?))
    }
}

impl Guest for Component {
    type Batch = Taken;
    type Counter = Counting;
    type Endpoint = Address;
    type Histogram = Measuring;
    type Logger = Logging;
    type Meter = Metering;
    type Span = Working;
    type Tracer = Tracing;

    fn traceparent(text: String) -> Result<Parent, Failure> {
        quiet();
        Ok(answered(&trace::traceparent(&text)?)?)
    }

    fn tracestate(values: Vec<String>) -> Result<State, Failure> {
        quiet();
        Ok(answered(&trace::tracestate(&listed(&values))?)?)
    }

    fn received(headers: Vec<(String, String)>) -> Result<Option<Context>, Failure> {
        quiet();
        Ok(answered(&trace::received(&listed(&headers))?)?)
    }

    fn carried(context: Handed) -> Result<Vec<(String, String)>, Failure> {
        Ok(answered(&trace::carried(&text(&context)?)?)?)
    }
}
