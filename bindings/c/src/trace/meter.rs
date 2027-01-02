//! A meter, its counters and its histograms: what counts and measures a
//! service's work, each set of attributes through the meter's redactor,
//! taken as an export to a collector or written as Prometheus' text.

use std::mem::MaybeUninit;

use lunarlight_bridge::Instant;
use lunarlight_bridge::trace::{Counter, Histogram, Meter};

use super::{LunarlightTraceEndpoint, LunarlightTraceExport, settled, taken};
use crate::abi::{
    Broken, LunarlightBuffer, LunarlightFailure, LunarlightStatus, answered, boundary, handed,
    handle, held,
};
use crate::redact::LunarlightRedactor;

/// What counts and measures a service's work.
pub struct LunarlightMeter(Meter, Broken);

handle!(LunarlightMeter(Meter));

/// A sum that only ever grows, told by its attributes.
pub struct LunarlightCounter(Counter, Broken);

handle!(LunarlightCounter(Counter));

/// What is measured of each piece of work, in buckets.
pub struct LunarlightHistogram(Histogram, Broken);

handle!(LunarlightHistogram(Histogram));

/// The meter the JSON at `described` configures, started at `now`, in
/// milliseconds after the Unix epoch, each text through `redactor`.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_trace_meter_new(
    described: *const u8,
    described_len: usize,
    redactor: Option<&LunarlightRedactor>,
    now: i64,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightMeter>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    boundary!(failure, place[out], held[redactor "the redactor"], read[text(described, described_len)] => {
        let meter = Meter::new(described, &redactor.0, Instant::of(now)?)?;
        Ok(handed(out, LunarlightMeter::of(meter)))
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
    boundary!(failure, place[out], held[meter "the meter"], read[text(name, name_len), text(description, description_len), text(unit, unit_len)] => {
        let counter = meter.0.counter(name, description, unit);
        Ok(handed(out, LunarlightCounter::of(counter)))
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
    boundary!(failure, place[out], held[meter "the meter"], read[text(name, name_len), text(description, description_len), text(unit, unit_len), text(bounds, bounds_len)] => {
        let histogram = meter.0.histogram(name, description, unit, bounds)?;
        Ok(handed(out, LunarlightHistogram::of(histogram)))
    })
}

/// Every metric read at `now`, in milliseconds after the Unix epoch, as an
/// export written to `out` that sends it to `endpoint`; or null written there
/// where there is no point to send. Of a meter whose temporality is delta,
/// reading starts the next interval.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_trace_meter_take(
    meter: Option<&LunarlightMeter>,
    endpoint: Option<&LunarlightTraceEndpoint>,
    now: i64,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightTraceExport>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    boundary!(failure, place[out], held[meter "the meter", endpoint "the endpoint"] => {
        Ok(taken(out, meter.0.take(&endpoint.0, Instant::of(now)?)))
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
    boundary!(failure, place[out] => {
        Ok(answered(out, held(meter, "the meter")?.0.counts()))
    })
}

/// Every metric as Prometheus' text, read at `now`, in milliseconds after
/// the Unix epoch, counted from when the meter started.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_trace_meter_prometheus(
    meter: Option<&LunarlightMeter>,
    now: i64,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    boundary!(failure, place[out] => {
        Ok(answered(out, held(meter, "the meter")?.0.prometheus(Instant::of(now)?)))
    })
}

/// Frees `_meter`. Its counters and histograms count on, for no one. A null
/// `_meter` is nothing to free.
/// The handle is dropped as the call ends, which frees it.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_trace_meter_free(_meter: Option<Box<LunarlightMeter>>) {}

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
    boundary!(failure, held[counter "the counter"], read[text(attributes, attributes_len)] => {
        counter.0.add(value, attributes)?;
        Ok(LunarlightStatus::Done)
    })
}

/// Frees `_counter`. The meter keeps its sums. A null `_counter` is nothing
/// to free.
/// The handle is dropped as the call ends, which frees it.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_trace_counter_free(_counter: Option<Box<LunarlightCounter>>) {}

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
    boundary!(failure, held[histogram "the histogram"], read[text(attributes, attributes_len)] => {
        histogram.0.record(value, attributes)?;
        Ok(LunarlightStatus::Done)
    })
}

/// Frees `_histogram`. The meter keeps its buckets. A null `_histogram` is
/// nothing to free.
/// The handle is dropped as the call ends, which frees it.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_trace_histogram_free(_histogram: Option<Box<LunarlightHistogram>>) {}
