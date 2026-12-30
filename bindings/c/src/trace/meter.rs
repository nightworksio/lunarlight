//! A meter, its counters and its histograms: what counts and measures a
//! service's work, each set of attributes through the meter's redactor,
//! taken as an export to a collector or written as Prometheus' text.

use std::mem::MaybeUninit;

use lunarlight_bridge::trace::{Counter, Histogram, Meter};

use super::{LunarlightTraceEndpoint, LunarlightTraceExport, settled, taken};
use crate::abi::{
    Broken, LunarlightBuffer, LunarlightFailure, LunarlightStatus, answered, called, handed,
    handle, held, place, text,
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
        Ok(handed(out, LunarlightHistogram::of(histogram)))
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
