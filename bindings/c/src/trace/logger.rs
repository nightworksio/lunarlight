//! A logger: what writes a service's log records, each text through its
//! redactor, carrying the trace and the span each was written in, and
//! keeps them until the host sends them to its collector.

use std::mem::MaybeUninit;

use lunarlight_bridge::trace::Logger;

use super::{LunarlightTraceEndpoint, LunarlightTraceExport, settled, taken};
use crate::abi::{
    Broken, LunarlightBuffer, LunarlightFailure, LunarlightStatus, answered, called, handed,
    handle, held, place, text, told,
};
use crate::redact::LunarlightRedactor;

/// What writes a service's log records and keeps them until the host
/// sends them.
pub struct LunarlightLogger(Logger, Broken);

handle!(LunarlightLogger(Logger));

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
        Ok(handed(out, LunarlightLogger::of(logger)))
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
