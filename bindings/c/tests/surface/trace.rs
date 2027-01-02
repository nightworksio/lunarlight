//! The bridge's `trace` module, through the C ABI. An export's body is
//! read once, as it is handed over, so the runner reads it as the bridge's.

use std::time::Duration;

use lunarlight_c::trace::logger::{
    LunarlightLogger, lunarlight_trace_logger_counts, lunarlight_trace_logger_due,
    lunarlight_trace_logger_emit, lunarlight_trace_logger_free, lunarlight_trace_logger_new,
    lunarlight_trace_logger_pending, lunarlight_trace_logger_settle, lunarlight_trace_logger_take,
};
use lunarlight_c::trace::meter::{
    LunarlightCounter, LunarlightHistogram, LunarlightMeter, lunarlight_trace_counter_add,
    lunarlight_trace_counter_free, lunarlight_trace_histogram_free,
    lunarlight_trace_histogram_record, lunarlight_trace_meter_counter,
    lunarlight_trace_meter_counts, lunarlight_trace_meter_free, lunarlight_trace_meter_histogram,
    lunarlight_trace_meter_new, lunarlight_trace_meter_prometheus, lunarlight_trace_meter_settle,
    lunarlight_trace_meter_take,
};
use lunarlight_c::trace::{
    LunarlightSpan, LunarlightTraceEndpoint, LunarlightTraceExport, LunarlightTracer,
    lunarlight_trace_carried, lunarlight_trace_endpoint_free, lunarlight_trace_endpoint_host,
    lunarlight_trace_endpoint_new, lunarlight_trace_export_body, lunarlight_trace_export_free,
    lunarlight_trace_export_host, lunarlight_trace_export_records, lunarlight_trace_export_request,
    lunarlight_trace_export_secret, lunarlight_trace_export_secrets,
    lunarlight_trace_export_signal, lunarlight_trace_received, lunarlight_trace_span_context,
    lunarlight_trace_span_end_ns, lunarlight_trace_span_free, lunarlight_trace_span_name,
    lunarlight_trace_span_recording, lunarlight_trace_span_set, lunarlight_trace_span_status,
    lunarlight_trace_traceparent, lunarlight_trace_tracer_begin,
    lunarlight_trace_tracer_carried_on, lunarlight_trace_tracer_counts,
    lunarlight_trace_tracer_due, lunarlight_trace_tracer_free, lunarlight_trace_tracer_new,
    lunarlight_trace_tracer_pending, lunarlight_trace_tracer_settle, lunarlight_trace_tracer_take,
    lunarlight_trace_tracestate,
};

use super::redact::Redactor;
use super::secret::{Secret, handles};
use super::{Failure, Instant, Owned, bytes, called, checked, kept, text};

/// What `call`, lent the text `given`, answers.
fn read(
    given: &str,
    call: unsafe extern "C" fn(
        *const u8,
        usize,
        Option<&mut super::Out<lunarlight_c::LunarlightBuffer>>,
        Option<&mut super::Out<lunarlight_c::LunarlightFailure>>,
    ) -> lunarlight_c::LunarlightStatus,
) -> Result<String, Failure> {
    called(|out, failure| {
        // SAFETY: the text is lent for the call.
        unsafe { call(given.as_ptr(), given.len(), out, failure) }
    })
    .map(text)
}

pub fn traceparent(given: &str) -> Result<String, Failure> {
    read(given, lunarlight_trace_traceparent)
}

pub fn tracestate(values: &str) -> Result<String, Failure> {
    read(values, lunarlight_trace_tracestate)
}

pub fn received(headers: &str) -> Result<String, Failure> {
    read(headers, lunarlight_trace_received)
}

pub fn carried(context: &str) -> Result<String, Failure> {
    read(context, lunarlight_trace_carried)
}

/// A collector's address and headers, held as secret handles.
pub struct Endpoint(pub Owned<LunarlightTraceEndpoint>);

impl Endpoint {
    pub fn new(given: &str, secrets: &[&Secret]) -> Result<Self, Failure> {
        let handles = handles(secrets);
        called(|out, failure| {
            // SAFETY: the endpoint and the handles are lent for the call.
            unsafe {
                lunarlight_trace_endpoint_new(
                    given.as_ptr(),
                    given.len(),
                    handles.as_ptr(),
                    handles.len(),
                    out,
                    failure,
                )
            }
        })
        .map(|made| Self(Owned::new(made, lunarlight_trace_endpoint_free)))
    }

    pub fn host(&self) -> String {
        text(
            called(|out, failure| lunarlight_trace_endpoint_host(self.0.lent(), out, failure))
                .unwrap(),
        )
    }
}

/// Records written as the request that sends them, with its body.
pub struct Export {
    pub held: Owned<LunarlightTraceExport>,
    body: Vec<u8>,
}

impl Export {
    /// The export a call wrote to its answer, or none where it wrote null.
    fn taken(taken: Option<Box<LunarlightTraceExport>>) -> Option<Self> {
        let held = Owned::new(Some(taken?), lunarlight_trace_export_free);
        let body =
            called(|out, failure| lunarlight_trace_export_body(held.lent(), out, failure)).unwrap();
        Some(Self {
            held,
            body: bytes(body),
        })
    }

    pub fn body(&self) -> &[u8] {
        &self.body
    }

    pub fn signal(&self) -> &'static str {
        kept(
            called(|out, failure| lunarlight_trace_export_signal(self.held.lent(), out, failure))
                .unwrap(),
        )
    }

    pub fn records(&self) -> usize {
        called(|out, failure| lunarlight_trace_export_records(self.held.lent(), out, failure))
            .unwrap()
    }

    pub fn host(&self) -> String {
        text(
            called(|out, failure| lunarlight_trace_export_host(self.held.lent(), out, failure))
                .unwrap(),
        )
    }

    pub fn request(&self) -> String {
        text(
            called(|out, failure| lunarlight_trace_export_request(self.held.lent(), out, failure))
                .unwrap(),
        )
    }

    /// Each secret its request names, in order, as a handle of the host's.
    pub fn secrets(&self) -> Vec<Secret> {
        let count: usize =
            called(|out, failure| lunarlight_trace_export_secrets(self.held.lent(), out, failure))
                .unwrap();
        (0..count)
            .map(|place| {
                let made = called(|out, failure| {
                    lunarlight_trace_export_secret(self.held.lent(), place, out, failure)
                });
                Secret(Owned::new(
                    made.unwrap(),
                    lunarlight_c::secret::lunarlight_secret_free,
                ))
            })
            .collect()
    }
}

/// What begins spans and keeps them until they are sent.
pub struct Tracer(pub Owned<LunarlightTracer>);

impl Tracer {
    pub fn new(described: &str, endpoint: &Endpoint, redactor: &Redactor) -> Result<Self, Failure> {
        called(|out, failure| {
            // SAFETY: the configuration is lent for the call.
            unsafe {
                lunarlight_trace_tracer_new(
                    described.as_ptr(),
                    described.len(),
                    endpoint.0.lent(),
                    redactor.0.lent(),
                    out,
                    failure,
                )
            }
        })
        .map(|made| Self(Owned::new(made, lunarlight_trace_tracer_free)))
    }

    pub fn begin(&self, begun: &str, random: &[u8], now: Instant) -> Result<Option<Span>, Failure> {
        let begun = called(|out, failure| {
            // SAFETY: the span and the random bytes are lent for the call.
            unsafe {
                lunarlight_trace_tracer_begin(
                    self.0.lent(),
                    begun.as_ptr(),
                    begun.len(),
                    random.as_ptr(),
                    random.len(),
                    now.milliseconds(),
                    out,
                    failure,
                )
            }
        })?;
        Ok(begun.map(|span| Span(Owned::new(Some(span), lunarlight_trace_span_free))))
    }

    pub fn carried_on(&self, headers: &str) -> Result<String, Failure> {
        called(|out, failure| {
            // SAFETY: the headers are lent for the call.
            unsafe {
                lunarlight_trace_tracer_carried_on(
                    self.0.lent(),
                    headers.as_ptr(),
                    headers.len(),
                    out,
                    failure,
                )
            }
        })
        .map(text)
    }

    pub fn counts(&self) -> String {
        text(
            called(|out, failure| lunarlight_trace_tracer_counts(self.0.lent(), out, failure))
                .unwrap(),
        )
    }

    pub fn pending(&self) -> usize {
        called(|out, failure| lunarlight_trace_tracer_pending(self.0.lent(), out, failure)).unwrap()
    }

    pub fn due(&self, now: Instant) -> bool {
        called(|out, failure| {
            lunarlight_trace_tracer_due(self.0.lent(), now.milliseconds(), out, failure)
        })
        .unwrap()
    }

    pub fn take(&self) -> Option<Export> {
        Export::taken(
            called(|out, failure| lunarlight_trace_tracer_take(self.0.lent(), out, failure))
                .unwrap(),
        )
    }

    pub fn settle(&self, records: usize, answer: &str, body: &[u8]) -> Result<usize, Failure> {
        called(|out, failure| {
            // SAFETY: the answer and the body are lent for the call.
            unsafe {
                lunarlight_trace_tracer_settle(
                    self.0.lent(),
                    records,
                    answer.as_ptr(),
                    answer.len(),
                    body.as_ptr(),
                    body.len(),
                    out,
                    failure,
                )
            }
        })
    }
}

/// One piece of work a tracer began.
pub struct Span(pub Owned<LunarlightSpan>);

impl Span {
    pub fn context(&self) -> String {
        text(
            called(|out, failure| lunarlight_trace_span_context(self.0.lent(), out, failure))
                .unwrap(),
        )
    }

    pub fn is_recording(&self) -> bool {
        called(|out, failure| lunarlight_trace_span_recording(self.0.lent(), out, failure)).unwrap()
    }

    pub fn name(&self, name: &str) {
        checked(|failure| {
            // SAFETY: the name is lent for the call.
            unsafe { lunarlight_trace_span_name(self.0.lent(), name.as_ptr(), name.len(), failure) }
        })
        .unwrap();
    }

    pub fn set(&self, attributes: &str) -> Result<(), Failure> {
        checked(|failure| {
            // SAFETY: the attributes are lent for the call.
            unsafe {
                lunarlight_trace_span_set(
                    self.0.lent(),
                    attributes.as_ptr(),
                    attributes.len(),
                    failure,
                )
            }
        })
    }

    pub fn status(&self, status: &str) -> Result<(), Failure> {
        checked(|failure| {
            // SAFETY: the status is lent for the call.
            unsafe {
                lunarlight_trace_span_status(self.0.lent(), status.as_ptr(), status.len(), failure)
            }
        })
    }

    pub fn end(&self, lasted: Duration) {
        let nanoseconds = u64::try_from(lasted.as_nanos()).unwrap();
        checked(|failure| lunarlight_trace_span_end_ns(self.0.lent(), nanoseconds, failure))
            .unwrap();
    }
}

/// What counts and measures a service's work.
pub struct Meter(pub Owned<LunarlightMeter>);

impl Meter {
    pub fn new(described: &str, redactor: &Redactor, now: Instant) -> Result<Self, Failure> {
        called(|out, failure| {
            // SAFETY: the configuration is lent for the call.
            unsafe {
                lunarlight_trace_meter_new(
                    described.as_ptr(),
                    described.len(),
                    redactor.0.lent(),
                    now.milliseconds(),
                    out,
                    failure,
                )
            }
        })
        .map(|made| Self(Owned::new(made, lunarlight_trace_meter_free)))
    }

    pub fn counter(&self, name: &str, description: &str, unit: &str) -> Counter {
        let made = called(|out, failure| {
            // SAFETY: the three texts are lent for the call.
            unsafe {
                lunarlight_trace_meter_counter(
                    self.0.lent(),
                    name.as_ptr(),
                    name.len(),
                    description.as_ptr(),
                    description.len(),
                    unit.as_ptr(),
                    unit.len(),
                    out,
                    failure,
                )
            }
        });
        Counter(Owned::new(made.unwrap(), lunarlight_trace_counter_free))
    }

    pub fn histogram(
        &self,
        name: &str,
        description: &str,
        unit: &str,
        bounds: &str,
    ) -> Result<Histogram, Failure> {
        called(|out, failure| {
            // SAFETY: the four texts are lent for the call.
            unsafe {
                lunarlight_trace_meter_histogram(
                    self.0.lent(),
                    name.as_ptr(),
                    name.len(),
                    description.as_ptr(),
                    description.len(),
                    unit.as_ptr(),
                    unit.len(),
                    bounds.as_ptr(),
                    bounds.len(),
                    out,
                    failure,
                )
            }
        })
        .map(|made| Histogram(Owned::new(made, lunarlight_trace_histogram_free)))
    }

    pub fn take(&self, endpoint: &Endpoint, now: Instant) -> Option<Export> {
        Export::taken(
            called(|out, failure| {
                lunarlight_trace_meter_take(
                    self.0.lent(),
                    endpoint.0.lent(),
                    now.milliseconds(),
                    out,
                    failure,
                )
            })
            .unwrap(),
        )
    }

    pub fn settle(&self, records: usize, answer: &str, body: &[u8]) -> Result<usize, Failure> {
        called(|out, failure| {
            // SAFETY: the answer and the body are lent for the call.
            unsafe {
                lunarlight_trace_meter_settle(
                    self.0.lent(),
                    records,
                    answer.as_ptr(),
                    answer.len(),
                    body.as_ptr(),
                    body.len(),
                    out,
                    failure,
                )
            }
        })
    }

    pub fn counts(&self) -> String {
        text(
            called(|out, failure| lunarlight_trace_meter_counts(self.0.lent(), out, failure))
                .unwrap(),
        )
    }

    pub fn prometheus(&self, now: Instant) -> String {
        text(
            called(|out, failure| {
                lunarlight_trace_meter_prometheus(self.0.lent(), now.milliseconds(), out, failure)
            })
            .unwrap(),
        )
    }
}

/// A sum that only ever grows.
pub struct Counter(pub Owned<LunarlightCounter>);

impl Counter {
    pub fn add(&self, value: u64, attributes: &str) -> Result<(), Failure> {
        checked(|failure| {
            // SAFETY: the attributes are lent for the call.
            unsafe {
                lunarlight_trace_counter_add(
                    self.0.lent(),
                    value,
                    attributes.as_ptr(),
                    attributes.len(),
                    failure,
                )
            }
        })
    }
}

/// What is measured of each piece of work, in buckets.
pub struct Histogram(pub Owned<LunarlightHistogram>);

impl Histogram {
    pub fn record(&self, value: f64, attributes: &str) -> Result<(), Failure> {
        checked(|failure| {
            // SAFETY: the attributes are lent for the call.
            unsafe {
                lunarlight_trace_histogram_record(
                    self.0.lent(),
                    value,
                    attributes.as_ptr(),
                    attributes.len(),
                    failure,
                )
            }
        })
    }
}

/// What writes a service's log records and keeps them until they are sent.
pub struct Logger(pub Owned<LunarlightLogger>);

impl Logger {
    pub fn new(described: &str, endpoint: &Endpoint, redactor: &Redactor) -> Result<Self, Failure> {
        called(|out, failure| {
            // SAFETY: the configuration is lent for the call.
            unsafe {
                lunarlight_trace_logger_new(
                    described.as_ptr(),
                    described.len(),
                    endpoint.0.lent(),
                    redactor.0.lent(),
                    out,
                    failure,
                )
            }
        })
        .map(|made| Self(Owned::new(made, lunarlight_trace_logger_free)))
    }

    pub fn emit(&self, emitted: &str, now: Instant) -> Result<(), Failure> {
        checked(|failure| {
            // SAFETY: the record is lent for the call.
            unsafe {
                lunarlight_trace_logger_emit(
                    self.0.lent(),
                    emitted.as_ptr(),
                    emitted.len(),
                    now.milliseconds(),
                    failure,
                )
            }
        })
    }

    pub fn counts(&self) -> String {
        text(
            called(|out, failure| lunarlight_trace_logger_counts(self.0.lent(), out, failure))
                .unwrap(),
        )
    }

    pub fn pending(&self) -> usize {
        called(|out, failure| lunarlight_trace_logger_pending(self.0.lent(), out, failure)).unwrap()
    }

    pub fn due(&self, now: Instant) -> bool {
        called(|out, failure| {
            lunarlight_trace_logger_due(self.0.lent(), now.milliseconds(), out, failure)
        })
        .unwrap()
    }

    pub fn take(&self) -> Option<Export> {
        Export::taken(
            called(|out, failure| lunarlight_trace_logger_take(self.0.lent(), out, failure))
                .unwrap(),
        )
    }

    pub fn settle(&self, records: usize, answer: &str, body: &[u8]) -> Result<usize, Failure> {
        called(|out, failure| {
            // SAFETY: the answer and the body are lent for the call.
            unsafe {
                lunarlight_trace_logger_settle(
                    self.0.lent(),
                    records,
                    answer.as_ptr(),
                    answer.len(),
                    body.as_ptr(),
                    body.len(),
                    out,
                    failure,
                )
            }
        })
    }
}
