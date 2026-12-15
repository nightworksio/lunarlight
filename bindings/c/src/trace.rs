//! `trace`: a span's context read from a request and carried on, and a
//! tracer, a meter and a logger that keep what they are told, each text
//! through a redactor, until the host sends it to its collector; over the
//! bridge's `trace` module, whose doc writes every configuration, context,
//! attribute, export and answer as JSON.
//!
//! The collector's address and the headers an endpoint is made with are
//! lent as secret handles, which `lunarlight_trace_endpoint_new`'s JSON
//! names by their places, and an export hands each back as a handle of
//! its own, `lunarlight_trace_export_secret`, so no credential crosses as
//! text either way. A host that cannot be called back tells each handle
//! the time, `now`, in milliseconds since the Unix epoch, and hands the
//! random bytes a span's ids are drawn from with each span it begins,
//! [`LUNARLIGHT_TRACE_MOST_DRAWN`] of them at most.

use std::mem::MaybeUninit;

use lunarlight_bridge::trace::{
    self as bridge, Counter, Endpoint, Export, Histogram, Logger, Meter, Span, Tracer,
};

use crate::abi::{
    LunarlightBuffer, LunarlightFailure, LunarlightStatus, LunarlightStr, answered, bytes, called,
    handed, held, place, secrets, text, told,
};
use crate::redact::LunarlightRedactor;
use crate::secret::{LunarlightSecret, LunarlightSecrets};

/// The most random bytes a span draws: a trace's id and its own. Written
/// out, as cbindgen writes a number and no path, and held to the bridge's.
pub const LUNARLIGHT_TRACE_MOST_DRAWN: usize = 24;

const _: () = assert!(LUNARLIGHT_TRACE_MOST_DRAWN == bridge::MOST_DRAWN);

/// A collector's address for one signal, how what is sent to it is
/// written, and the headers each request to it carries, held as secrets.
pub struct LunarlightTraceEndpoint(Endpoint);

/// Records taken from a tracer, a meter or a logger, written as the
/// request that sends them.
pub struct LunarlightTraceExport(Export);

/// What begins spans and keeps them until the host sends them.
pub struct LunarlightTracer(Tracer);

/// One piece of work a tracer began. What it is told is kept once it ends.
pub struct LunarlightSpan(Span);

/// What counts and measures a service's work.
pub struct LunarlightMeter(Meter);

/// A sum that only ever grows, told by its attributes.
pub struct LunarlightCounter(Counter);

/// What is measured of each piece of work, in buckets.
pub struct LunarlightHistogram(Histogram);

/// What writes a service's log records and keeps them until the host
/// sends them.
pub struct LunarlightLogger(Logger);

/// What the call of the bridge's that answers JSON, lent the text `len`
/// bytes long at `ptr`, writes to `out`.
///
/// # Safety
///
/// As [`text`] asks.
unsafe fn read_with(
    ptr: *const u8,
    len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
    call: impl FnOnce(&str) -> Result<String, lunarlight_bridge::Failure>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        // SAFETY: this function's caller lends `len` bytes at `ptr`.
        let lent = unsafe { text(ptr, len) }?;
        Ok(answered(out, call(lent)?))
    })
}

/// The `traceparent` at `text`, read, as JSON: `{ "trace_id",
/// "parent_id", "sampled", "written" }`.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_trace_traceparent(
    text: *const u8,
    text_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    // SAFETY: the caller lends `text_len` bytes at `text`.
    unsafe { read_with(text, text_len, out, failure, bridge::traceparent) }
}

/// The `tracestate` the JSON list of texts at `values` says together, as
/// JSON: `{ "members", "written" }`.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_trace_tracestate(
    values: *const u8,
    values_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    // SAFETY: the caller lends `values_len` bytes at `values`.
    unsafe { read_with(values, values_len, out, failure, bridge::tracestate) }
}

/// The context a request was sent with, its headers `[[name, value], …]`
/// at `headers`, as JSON, or `null` where it carries no trace on.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_trace_received(
    headers: *const u8,
    headers_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    // SAFETY: the caller lends `headers_len` bytes at `headers`.
    unsafe { read_with(headers, headers_len, out, failure, bridge::received) }
}

/// The headers a request carries the context at `context` on in, as JSON:
/// `[["traceparent", …], ["tracestate", …]]`.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_trace_carried(
    context: *const u8,
    context_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    // SAFETY: the caller lends `context_len` bytes at `context`.
    unsafe { read_with(context, context_len, out, failure, bridge::carried) }
}

/// The endpoint the JSON at `given` writes, its address and each header's
/// value the secret at its place among `secrets`.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_trace_endpoint_new(
    given: *const u8,
    given_len: usize,
    secrets: LunarlightSecrets,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightTraceEndpoint>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        // SAFETY: the caller lends `given_len` bytes at `given`.
        let given = unsafe { text(given, given_len) }?;
        // SAFETY: the caller lends the handles `secrets` points to.
        let secrets = unsafe { self::secrets(secrets) }?;
        let endpoint = Endpoint::new(given, &secrets)?;
        Ok(handed(out, LunarlightTraceEndpoint(endpoint)))
    })
}

/// The host its address names, without its port: the one part of it that
/// is shown.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_trace_endpoint_host(
    endpoint: Option<&LunarlightTraceEndpoint>,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        let endpoint = held(endpoint, "the endpoint")?;
        Ok(answered(out, endpoint.0.host()))
    })
}

/// Frees `endpoint`. A null `endpoint` is nothing to free.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_trace_endpoint_free(endpoint: Option<Box<LunarlightTraceEndpoint>>) {
    drop(endpoint);
}

/// What it sends, `traces`, `metrics` or `logs`, which the library keeps.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_trace_export_signal(
    export: Option<&LunarlightTraceExport>,
    out: Option<&mut MaybeUninit<LunarlightStr>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        let export = held(export, "the export")?;
        Ok(told(out, LunarlightStr::of(export.0.signal())))
    })
}

/// How many records it sends: spans, data points or log records.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_trace_export_records(
    export: Option<&LunarlightTraceExport>,
    out: Option<&mut MaybeUninit<usize>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        Ok(told(out, held(export, "the export")?.0.records()))
    })
}

/// The host it is sent to.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_trace_export_host(
    export: Option<&LunarlightTraceExport>,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        Ok(answered(out, held(export, "the export")?.0.host()))
    })
}

/// The request that sends it, as JSON: `{ "method", "url", "headers",
/// "most" }`, each secret named by its place, `{ "secret": n }`.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_trace_export_request(
    export: Option<&LunarlightTraceExport>,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        Ok(answered(out, held(export, "the export")?.0.request()))
    })
}

/// How many secrets its request names.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_trace_export_secrets(
    export: Option<&LunarlightTraceExport>,
    out: Option<&mut MaybeUninit<usize>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        Ok(told(out, held(export, "the export")?.0.secrets().len()))
    })
}

/// The secret its request names at `place`, as a handle of the host's own,
/// which it exposes as it sends the request and frees.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_trace_export_secret(
    export: Option<&LunarlightTraceExport>,
    place: usize,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightSecret>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = self::place(out)?;
        let export = held(export, "the export")?;
        let secret = export.0.secrets().get(place).ok_or_else(|| {
            lunarlight_bridge::Failure::new(
                lunarlight_bridge::Failure::REQUEST,
                format_args!("the request names no secret at {place}"),
            )
        })?;
        Ok(handed(out, LunarlightSecret(secret.clone())))
    })
}

/// The body its request sends.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_trace_export_body(
    export: Option<&LunarlightTraceExport>,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        Ok(answered(out, held(export, "the export")?.0.body()))
    })
}

/// Frees `export`. A null `export` is nothing to free.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_trace_export_free(export: Option<Box<LunarlightTraceExport>>) {
    drop(export);
}

/// Writes `taken` where `out` points: its handle, or null where nothing
/// was taken.
fn taken(
    out: &mut MaybeUninit<Option<Box<LunarlightTraceExport>>>,
    taken: Option<Export>,
) -> LunarlightStatus {
    out.write(taken.map(|export| Box::new(LunarlightTraceExport(export))));
    LunarlightStatus::Done
}

/// What the collector answered, the JSON at `answer` with the body's bytes
/// at `body`, of the `records` records an export sent, counted by `settle`,
/// with how many it took written to `out`.
///
/// # Safety
///
/// As [`text`] asks, of `answer`, and as [`bytes`] asks, of `body`.
unsafe fn settled(
    (answer, answer_len): (*const u8, usize),
    (body, body_len): (*const u8, usize),
    out: Option<&mut MaybeUninit<usize>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
    settle: impl FnOnce(&str, &[u8]) -> Result<usize, lunarlight_bridge::Failure>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        // SAFETY: this function's caller lends `answer_len` bytes at
        // `answer`.
        let answer = unsafe { text(answer, answer_len) }?;
        // SAFETY: this function's caller lends `body_len` bytes at `body`.
        let body = unsafe { bytes(body, body_len) }?;
        Ok(told(out, settle(answer, body)?))
    })
}

/// The tracer the JSON at `described` configures, sending its spans to
/// `endpoint`, each text through `redactor`.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_trace_tracer_new(
    described: *const u8,
    described_len: usize,
    endpoint: Option<&LunarlightTraceEndpoint>,
    redactor: Option<&LunarlightRedactor>,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightTracer>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        let endpoint = held(endpoint, "the endpoint")?;
        let redactor = held(redactor, "the redactor")?;
        // SAFETY: the caller lends `described_len` bytes at `described`.
        let described = unsafe { text(described, described_len) }?;
        let tracer = Tracer::new(described, &endpoint.0, &redactor.0)?;
        Ok(handed(out, LunarlightTracer(tracer)))
    })
}

/// A span, begun at `now` as the JSON at `begun` says, its ids drawn from
/// the bytes at `random`, written to `out`; or null written there where
/// `random` holds too few bytes, which the tracer counts as `undrawn`.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_trace_tracer_begin(
    tracer: Option<&LunarlightTracer>,
    begun: *const u8,
    begun_len: usize,
    random: *const u8,
    random_len: usize,
    now: f64,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightSpan>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        let tracer = held(tracer, "the tracer")?;
        // SAFETY: the caller lends `begun_len` bytes at `begun`.
        let begun = unsafe { text(begun, begun_len) }?;
        // SAFETY: the caller lends `random_len` bytes at `random`.
        let random = unsafe { bytes(random, random_len) }?;
        let span = tracer.0.begin(begun, random, now)?;
        out.write(span.map(|span| Box::new(LunarlightSpan(span))));
        Ok(LunarlightStatus::Done)
    })
}

/// The context of the trace a request carries on, its headers
/// `[[name, value], …]` at `headers`, as JSON, or `null` where it carries
/// none or the tracer restarts every trace.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_trace_tracer_carried_on(
    tracer: Option<&LunarlightTracer>,
    headers: *const u8,
    headers_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        let tracer = held(tracer, "the tracer")?;
        // SAFETY: the caller lends `headers_len` bytes at `headers`.
        let headers = unsafe { text(headers, headers_len) }?;
        Ok(answered(out, tracer.0.carried_on(headers)?))
    })
}

/// What came of every span so far, as JSON: `{ "ended", "dropped",
/// "undrawn", "sent", "rejected", "failed" }`.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_trace_tracer_counts(
    tracer: Option<&LunarlightTracer>,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        Ok(answered(out, held(tracer, "the tracer")?.0.counts()))
    })
}

/// How many spans have ended and are held, not sent yet.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_trace_tracer_pending(
    tracer: Option<&LunarlightTracer>,
    out: Option<&mut MaybeUninit<usize>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        Ok(told(out, held(tracer, "the tracer")?.0.pending()))
    })
}

/// Whether what it holds is due to be sent at `now`.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_trace_tracer_due(
    tracer: Option<&LunarlightTracer>,
    now: f64,
    out: Option<&mut MaybeUninit<bool>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        Ok(told(out, held(tracer, "the tracer")?.0.due(now)))
    })
}

/// The oldest spans it holds, a batch of them, as an export written to
/// `out`; or null written there where it holds none.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_trace_tracer_take(
    tracer: Option<&LunarlightTracer>,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightTraceExport>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        Ok(taken(out, held(tracer, "the tracer")?.0.take()))
    })
}

/// Counts what the collector answered, the JSON at `answer` with the
/// body's bytes at `body`, of the `records` spans an export sent: `DONE`
/// with how many it took written to `out`, or a failure of the export's
/// kind, `unanswered`, `refused` or `failed`, whose detail says how many
/// `records` were lost, whether the next request `may_pass`, and the
/// `status` the collector answered with.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_trace_tracer_settle(
    tracer: Option<&LunarlightTracer>,
    records: usize,
    answer: *const u8,
    answer_len: usize,
    body: *const u8,
    body_len: usize,
    out: Option<&mut MaybeUninit<usize>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    // SAFETY: the caller lends `answer_len` bytes at `answer` and
    // `body_len` at `body`, as `settled` asks.
    unsafe {
        settled(
            (answer, answer_len),
            (body, body_len),
            out,
            failure,
            |answer, body| held(tracer, "the tracer")?.0.settle(records, answer, body),
        )
    }
}

/// Frees `tracer`, and every span it holds that was not taken. A null
/// `tracer` is nothing to free.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_trace_tracer_free(tracer: Option<Box<LunarlightTracer>>) {
    drop(tracer);
}

/// Its context, as JSON.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_trace_span_context(
    span: Option<&LunarlightSpan>,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        Ok(answered(out, held(span, "the span")?.0.context()))
    })
}

/// Whether what it is told is kept: it has not ended, and its trace is
/// sampled.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_trace_span_recording(
    span: Option<&LunarlightSpan>,
    out: Option<&mut MaybeUninit<bool>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        Ok(told(out, held(span, "the span")?.0.is_recording()))
    })
}

/// Names it the text at `name`, in place of the name it was begun with.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_trace_span_name(
    span: Option<&LunarlightSpan>,
    name: *const u8,
    name_len: usize,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let span = held(span, "the span")?;
        // SAFETY: the caller lends `name_len` bytes at `name`.
        let name = unsafe { text(name, name_len) }?;
        span.0.name(name);
        Ok(LunarlightStatus::Done)
    })
}

/// Says each of the attributes, the JSON list at `attributes`, of it.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_trace_span_set(
    span: Option<&LunarlightSpan>,
    attributes: *const u8,
    attributes_len: usize,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let span = held(span, "the span")?;
        // SAFETY: the caller lends `attributes_len` bytes at `attributes`.
        let attributes = unsafe { text(attributes, attributes_len) }?;
        span.0.set(attributes)?;
        Ok(LunarlightStatus::Done)
    })
}

/// Says how it went, the JSON at `status`: `"unset"`, `"ok"` or
/// `{ "error": "words" }`.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_trace_span_status(
    span: Option<&LunarlightSpan>,
    status: *const u8,
    status_len: usize,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let span = held(span, "the span")?;
        // SAFETY: the caller lends `status_len` bytes at `status`.
        let status = unsafe { text(status, status_len) }?;
        span.0.status(status)?;
        Ok(LunarlightStatus::Done)
    })
}

/// Ends it at `now`, keeping it to be sent where its trace is sampled. It
/// is ended once: what is told it after is not kept.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_trace_span_end(
    span: Option<&LunarlightSpan>,
    now: f64,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        held(span, "the span")?.0.end(now);
        Ok(LunarlightStatus::Done)
    })
}

/// Frees `span`. One that has not ended is not kept. A null `span` is
/// nothing to free.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_trace_span_free(span: Option<Box<LunarlightSpan>>) {
    drop(span);
}

/// The meter the JSON at `described` configures, started at `now`, each
/// text through `redactor`.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_trace_meter_new(
    described: *const u8,
    described_len: usize,
    redactor: Option<&LunarlightRedactor>,
    now: f64,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightMeter>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        let redactor = held(redactor, "the redactor")?;
        // SAFETY: the caller lends `described_len` bytes at `described`.
        let described = unsafe { text(described, described_len) }?;
        let meter = Meter::new(described, &redactor.0, now)?;
        Ok(handed(out, LunarlightMeter(meter)))
    })
}

/// The counter named at `name`, which the text at `description` says and
/// which counts in the unit at `unit`. Asked for again by the same name,
/// the meter hands out the same one.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_trace_meter_counter(
    meter: Option<&LunarlightMeter>,
    name: *const u8,
    name_len: usize,
    description: *const u8,
    description_len: usize,
    unit: *const u8,
    unit_len: usize,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightCounter>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        let meter = held(meter, "the meter")?;
        // SAFETY: the caller lends `name_len` bytes at `name`.
        let name = unsafe { text(name, name_len) }?;
        // SAFETY: the caller lends `description_len` bytes at `description`.
        let description = unsafe { text(description, description_len) }?;
        // SAFETY: the caller lends `unit_len` bytes at `unit`.
        let unit = unsafe { text(unit, unit_len) }?;
        let counter = meter.0.counter(name, description, unit);
        Ok(handed(out, LunarlightCounter(counter)))
    })
}

/// The histogram named at `name`, which the text at `description` says,
/// which measures in the unit at `unit`, and whose buckets are bounded by
/// the JSON list of numbers at `bounds`, or `null` for the default bounds.
/// Asked for again by the same name, the meter hands out the same one,
/// with the bounds it was first given.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_trace_meter_histogram(
    meter: Option<&LunarlightMeter>,
    name: *const u8,
    name_len: usize,
    description: *const u8,
    description_len: usize,
    unit: *const u8,
    unit_len: usize,
    bounds: *const u8,
    bounds_len: usize,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightHistogram>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        let meter = held(meter, "the meter")?;
        // SAFETY: the caller lends `name_len` bytes at `name`.
        let name = unsafe { text(name, name_len) }?;
        // SAFETY: the caller lends `description_len` bytes at `description`.
        let description = unsafe { text(description, description_len) }?;
        // SAFETY: the caller lends `unit_len` bytes at `unit`.
        let unit = unsafe { text(unit, unit_len) }?;
        // SAFETY: the caller lends `bounds_len` bytes at `bounds`.
        let bounds = unsafe { text(bounds, bounds_len) }?;
        let histogram = meter.0.histogram(name, description, unit, bounds)?;
        Ok(handed(out, LunarlightHistogram(histogram)))
    })
}

/// Every metric read at `now`, as an export written to `out` that sends it
/// to `endpoint`; or null written there where there is no point to send.
/// Of a meter whose temporality is delta, reading starts the next
/// interval.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_trace_meter_take(
    meter: Option<&LunarlightMeter>,
    endpoint: Option<&LunarlightTraceEndpoint>,
    now: f64,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightTraceExport>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        let meter = held(meter, "the meter")?;
        let endpoint = held(endpoint, "the endpoint")?;
        Ok(taken(out, meter.0.take(&endpoint.0, now)))
    })
}

/// Counts what the collector answered of the `records` points an export
/// sent, as `lunarlight_trace_tracer_settle` does.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_trace_meter_settle(
    meter: Option<&LunarlightMeter>,
    records: usize,
    answer: *const u8,
    answer_len: usize,
    body: *const u8,
    body_len: usize,
    out: Option<&mut MaybeUninit<usize>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    // SAFETY: the caller lends `answer_len` bytes at `answer` and
    // `body_len` at `body`, as `settled` asks.
    unsafe {
        settled(
            (answer, answer_len),
            (body, body_len),
            out,
            failure,
            |answer, body| held(meter, "the meter")?.0.settle(records, answer, body),
        )
    }
}

/// What came of every point so far, as `lunarlight_trace_tracer_counts`
/// writes it.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_trace_meter_counts(
    meter: Option<&LunarlightMeter>,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        Ok(answered(out, held(meter, "the meter")?.0.counts()))
    })
}

/// Every metric as Prometheus' text, read at `now`, counted from when the
/// meter started.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_trace_meter_prometheus(
    meter: Option<&LunarlightMeter>,
    now: f64,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        Ok(answered(out, held(meter, "the meter")?.0.prometheus(now)))
    })
}

/// Frees `meter`. Its counters and histograms count on, for no one. A null
/// `meter` is nothing to free.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_trace_meter_free(meter: Option<Box<LunarlightMeter>>) {
    drop(meter);
}

/// Adds `value` to the sum of the set of attributes, the JSON list at
/// `attributes`.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_trace_counter_add(
    counter: Option<&LunarlightCounter>,
    value: u64,
    attributes: *const u8,
    attributes_len: usize,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let counter = held(counter, "the counter")?;
        // SAFETY: the caller lends `attributes_len` bytes at `attributes`.
        let attributes = unsafe { text(attributes, attributes_len) }?;
        counter.0.add(value, attributes)?;
        Ok(LunarlightStatus::Done)
    })
}

/// Frees `counter`. The meter keeps its sums. A null `counter` is nothing
/// to free.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_trace_counter_free(counter: Option<Box<LunarlightCounter>>) {
    drop(counter);
}

/// Counts `value` in the buckets of the set of attributes, the JSON list
/// at `attributes`. A value that is no number, or is infinite, is passed
/// over.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_trace_histogram_record(
    histogram: Option<&LunarlightHistogram>,
    value: f64,
    attributes: *const u8,
    attributes_len: usize,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let histogram = held(histogram, "the histogram")?;
        // SAFETY: the caller lends `attributes_len` bytes at `attributes`.
        let attributes = unsafe { text(attributes, attributes_len) }?;
        histogram.0.record(value, attributes)?;
        Ok(LunarlightStatus::Done)
    })
}

/// Frees `histogram`. The meter keeps its buckets. A null `histogram` is
/// nothing to free.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_trace_histogram_free(histogram: Option<Box<LunarlightHistogram>>) {
    drop(histogram);
}

/// The logger the JSON at `described` configures, sending its records to
/// `endpoint`, each text through `redactor`.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_trace_logger_new(
    described: *const u8,
    described_len: usize,
    endpoint: Option<&LunarlightTraceEndpoint>,
    redactor: Option<&LunarlightRedactor>,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightLogger>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        let endpoint = held(endpoint, "the endpoint")?;
        let redactor = held(redactor, "the redactor")?;
        // SAFETY: the caller lends `described_len` bytes at `described`.
        let described = unsafe { text(described, described_len) }?;
        let logger = Logger::new(described, &endpoint.0, &redactor.0)?;
        Ok(handed(out, LunarlightLogger(logger)))
    })
}

/// Writes the record the JSON at `emitted` says at `now`.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_trace_logger_emit(
    logger: Option<&LunarlightLogger>,
    emitted: *const u8,
    emitted_len: usize,
    now: f64,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let logger = held(logger, "the logger")?;
        // SAFETY: the caller lends `emitted_len` bytes at `emitted`.
        let emitted = unsafe { text(emitted, emitted_len) }?;
        logger.0.emit(emitted, now)?;
        Ok(LunarlightStatus::Done)
    })
}

/// What came of every record so far, as `lunarlight_trace_tracer_counts`
/// writes it.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_trace_logger_counts(
    logger: Option<&LunarlightLogger>,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        Ok(answered(out, held(logger, "the logger")?.0.counts()))
    })
}

/// How many records it holds, not sent yet.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_trace_logger_pending(
    logger: Option<&LunarlightLogger>,
    out: Option<&mut MaybeUninit<usize>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        Ok(told(out, held(logger, "the logger")?.0.pending()))
    })
}

/// Whether what it holds is due to be sent at `now`.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_trace_logger_due(
    logger: Option<&LunarlightLogger>,
    now: f64,
    out: Option<&mut MaybeUninit<bool>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        Ok(told(out, held(logger, "the logger")?.0.due(now)))
    })
}

/// The oldest records it holds, a batch of them, as an export written to
/// `out`; or null written there where it holds none.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_trace_logger_take(
    logger: Option<&LunarlightLogger>,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightTraceExport>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        Ok(taken(out, held(logger, "the logger")?.0.take()))
    })
}

/// Counts what the collector answered of the `records` records an export
/// sent, as `lunarlight_trace_tracer_settle` does.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_trace_logger_settle(
    logger: Option<&LunarlightLogger>,
    records: usize,
    answer: *const u8,
    answer_len: usize,
    body: *const u8,
    body_len: usize,
    out: Option<&mut MaybeUninit<usize>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    // SAFETY: the caller lends `answer_len` bytes at `answer` and
    // `body_len` at `body`, as `settled` asks.
    unsafe {
        settled(
            (answer, answer_len),
            (body, body_len),
            out,
            failure,
            |answer, body| held(logger, "the logger")?.0.settle(records, answer, body),
        )
    }
}

/// Frees `logger`, and every record it holds that was not taken. A null
/// `logger` is nothing to free.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_trace_logger_free(logger: Option<Box<LunarlightLogger>>) {
    drop(logger);
}
