//! `trace`, over the component.

use std::time::Duration;

use serde_json::{Value, json};

use super::redact::Redactor;
use super::secret::Secret;
use super::{Failure, Instant, failed, typed, written};
use crate::caller::nightworksio::lunarlight::trace as wit;
use crate::surface;

impl From<wit::Failure> for Failure {
    fn from(failure: wit::Failure) -> Self {
        failed(&failure.kind, failure.message, |misdirected| misdirected)
    }
}

impl From<wit::ExportFailure> for Failure {
    fn from(failure: wit::ExportFailure) -> Self {
        failed(&failure.kind, failure.message, |lost| lost)
    }
}

/// The service `described` configures, with what may be left out of it, and
/// its JSON.
fn service(described: &str) -> (wit::Service, Value) {
    let mut given: Value = serde_json::from_str(described).unwrap();
    for (name, default) in [("resource", json!([])), ("limits", json!({}))] {
        if given[name].is_null() {
            given[name] = default;
        }
    }
    (typed(&given.to_string(), &[]).unwrap(), given)
}

/// A context as a runner hands one back: another service's, unless it says.
fn handed(context: &mut Value) {
    if !context.is_null() && context["remote"].is_null() {
        context["remote"] = json!(true);
    }
}

fn attributes(json: &str) -> Vec<wit::Attribute> {
    typed(json, &[]).unwrap()
}

/// What `settle` answers `records` of an export the collector answered
/// `answer` and `body`.
fn settled(
    answer: &str,
    body: &[u8],
    settle: impl FnOnce(Result<&wit::Response, &wit::Unanswered>) -> Result<u32, wit::ExportFailure>,
) -> Result<usize, Failure> {
    let answer: Value = serde_json::from_str(answer).unwrap();
    let response = wit::Response {
        status: serde_json::from_value(answer["status"].clone()).unwrap(),
        headers: serde_json::from_value(answer["headers"].clone()).unwrap(),
        body: body.to_vec(),
    };
    Ok(usize::try_from(settle(Ok(&response))?).unwrap())
}

fn counted(records: usize) -> u32 {
    u32::try_from(records).unwrap()
}

pub struct Endpoint(pub wit::Endpoint);

impl Endpoint {
    pub fn new(given: &str, secrets: &[&Secret]) -> Result<Self, Failure> {
        let given: Value = serde_json::from_str(given).unwrap();
        let encoding = match given["encoding"].as_str().unwrap() {
            "json" => wit::Encoding::Json,
            "protobuf" => wit::Encoding::Protobuf,
            _ => wit::Encoding::Grpc(serde_json::from_value(given["signal"].clone()).unwrap()),
        };
        let url: wit::Text<'_> = typed(&given["url"].to_string(), secrets).unwrap();
        let headers = given.get("headers").cloned().unwrap_or_else(|| json!([]));
        let headers: Vec<(String, &wit::Secret)> = typed(&headers.to_string(), secrets).unwrap();
        Ok(Self(wit::Endpoint::new(encoding, &url, &headers)?))
    }

    pub fn host(&self) -> String {
        self.0.host()
    }
}

pub struct Export {
    pub batch: wit::Batch,
    body: Vec<u8>,
}

impl Export {
    fn of(batch: wit::Batch) -> Self {
        let body = batch.body();
        Self { batch, body }
    }

    pub fn body(&self) -> &[u8] {
        &self.body
    }

    pub fn records(&self) -> usize {
        usize::try_from(self.batch.records()).unwrap()
    }
}

pub struct Tracer(pub wit::Tracer);

impl Tracer {
    pub fn new(described: &str, endpoint: &Endpoint, redactor: &Redactor) -> Result<Self, Failure> {
        let (service, given) = service(described);
        let restarting = given["restarting"] == true;
        let tracer = wit::Tracer::new(&service, restarting, &endpoint.0, &redactor.0)?;
        Ok(Self(tracer))
    }

    pub fn begin(&self, begun: &str, random: &[u8], now: Instant) -> Result<Option<Span>, Failure> {
        let mut begun: Value = serde_json::from_str(begun).unwrap();
        handed(&mut begun["parent"]);
        let begun: wit::Begun = typed(&begun.to_string(), &[]).unwrap();
        Ok(self
            .0
            .begin(&begun, random, surface::handed(now))?
            .map(Span))
    }

    pub fn take(&self) -> Option<Export> {
        self.0.take().map(Export::of)
    }

    pub fn settle(&self, records: usize, answer: &str, body: &[u8]) -> Result<usize, Failure> {
        settled(answer, body, |answer| {
            self.0.settle(counted(records), answer)
        })
    }
}

pub struct Span(pub wit::Span);

impl Span {
    pub fn context(&self) -> String {
        written(&self.0.context().unwrap())
    }

    pub fn set(&self, told: &str) -> Result<(), Failure> {
        Ok(self.0.set(&attributes(told))?)
    }

    pub fn status(&self, status: &str) -> Result<(), Failure> {
        Ok(self
            .0
            .status(&typed::<wit::SpanStatus>(status, &[]).unwrap())?)
    }

    pub fn end(&self, lasted: Duration) {
        self.0.end(wit::Lasting {
            seconds: lasted.as_secs(),
            nanoseconds: lasted.subsec_nanos(),
        });
    }
}

pub struct Meter(pub wit::Meter);

impl Meter {
    pub fn new(described: &str, redactor: &Redactor, now: Instant) -> Result<Self, Failure> {
        let (service, given) = service(described);
        let temporality = serde_json::from_value(given["temporality"].clone()).unwrap();
        Ok(Self(wit::Meter::new(
            &service,
            temporality,
            &redactor.0,
            surface::handed(now),
        )?))
    }

    pub fn counter(&self, name: &str, description: &str, unit: &str) -> Counter {
        Counter(self.0.counter(name, description, unit))
    }

    pub fn histogram(
        &self,
        name: &str,
        description: &str,
        unit: &str,
        bounds: &str,
    ) -> Result<Histogram, Failure> {
        let bounds: Option<Vec<f64>> = serde_json::from_str(bounds).unwrap();
        let histogram = self
            .0
            .histogram(name, description, unit, bounds.as_deref())?;
        Ok(Histogram(histogram))
    }

    pub fn take(&self, endpoint: &Endpoint, now: Instant) -> Option<Export> {
        let taken = self.0.take(&endpoint.0, surface::handed(now));
        taken.unwrap().map(Export::of)
    }

    pub fn settle(&self, records: usize, answer: &str, body: &[u8]) -> Result<usize, Failure> {
        settled(answer, body, |answer| {
            self.0.settle(counted(records), answer)
        })
    }

    pub fn prometheus(&self, now: Instant) -> String {
        self.0.prometheus(surface::handed(now)).unwrap()
    }
}

pub struct Counter(wit::Counter);

impl Counter {
    pub fn add(&self, value: u64, told: &str) -> Result<(), Failure> {
        Ok(self.0.add(value, &attributes(told))?)
    }
}

pub struct Histogram(wit::Histogram);

impl Histogram {
    pub fn record(&self, value: f64, told: &str) -> Result<(), Failure> {
        Ok(self.0.record(value, &attributes(told))?)
    }
}

pub struct Logger(pub wit::Logger);

impl Logger {
    pub fn new(described: &str, endpoint: &Endpoint, redactor: &Redactor) -> Result<Self, Failure> {
        let (service, _) = service(described);
        Ok(Self(wit::Logger::new(&service, &endpoint.0, &redactor.0)?))
    }

    pub fn emit(&self, emitted: &str, now: Instant) -> Result<(), Failure> {
        let mut emitted: Value = serde_json::from_str(emitted).unwrap();
        handed(&mut emitted["context"]);
        if emitted["attributes"].is_null() {
            emitted["attributes"] = json!([]);
        }
        let emitted: wit::Emitted = typed(&emitted.to_string(), &[]).unwrap();
        Ok(self.0.emit(&emitted, surface::handed(now))?)
    }

    pub fn take(&self) -> Option<Export> {
        self.0.take().map(Export::of)
    }

    pub fn settle(&self, records: usize, answer: &str, body: &[u8]) -> Result<usize, Failure> {
        settled(answer, body, |answer| {
            self.0.settle(counted(records), answer)
        })
    }
}

pub fn traceparent(text: &str) -> Result<String, Failure> {
    Ok(written(&wit::traceparent(text)?))
}

pub fn tracestate(values: &str) -> Result<String, Failure> {
    let values: Vec<String> = serde_json::from_str(values).unwrap();
    Ok(written(&wit::tracestate(&values)?))
}

pub fn received(headers: &str) -> Result<String, Failure> {
    let headers: Vec<(String, String)> = serde_json::from_str(headers).unwrap();
    Ok(written(&wit::received(&headers)?))
}
