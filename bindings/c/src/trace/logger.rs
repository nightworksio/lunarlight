//! A logger: what writes a service's log records, each text through its
//! redactor, carrying the trace and the span each was written in, and
//! keeps them until the host sends them to its collector.

use std::mem::MaybeUninit;

use lunarlight_bridge::Instant;
use lunarlight_bridge::trace::Logger;

use super::{LunarlightTraceEndpoint, LunarlightTraceExport, settled, taken};
use crate::abi::{
    Broken, LunarlightBuffer, LunarlightFailure, LunarlightStatus, answered, boundary, handed,
    handle, held, told,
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
    boundary!(failure, place[out], held[endpoint "the endpoint", redactor "the redactor"], read[text(described, described_len)] => {
        let logger = Logger::new(described, &endpoint.0, &redactor.0)?;
        Ok(handed(out, LunarlightLogger::of(logger)))
    })
}

/// Writes the record the JSON at `emitted` says at `now`, in milliseconds
/// after the Unix epoch.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_trace_logger_emit(
    logger: Option<&LunarlightLogger>,
    emitted: *const u8,
    emitted_len: usize,
    now: i64,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    boundary!(failure, held[logger "the logger"], read[text(emitted, emitted_len)] => {
        logger.0.emit(emitted, Instant::of(now)?)?;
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
    boundary!(failure, place[out] => {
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
    boundary!(failure, place[out] => {
        Ok(told(out, held(logger, "the logger")?.0.pending()))
    })
}

/// Whether what it holds is due to be sent at `now`, in milliseconds after
/// the Unix epoch.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_trace_logger_due(
    logger: Option<&LunarlightLogger>,
    now: i64,
    out: Option<&mut MaybeUninit<bool>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    boundary!(failure, place[out] => {
        Ok(told(out, held(logger, "the logger")?.0.due(Instant::of(now)?)))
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
    boundary!(failure, place[out] => {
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

/// Frees `_logger`, and every record it holds that was not taken. A null
/// `_logger` is nothing to free.
/// The handle is dropped as the call ends, which frees it.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_trace_logger_free(_logger: Option<Box<LunarlightLogger>>) {}
