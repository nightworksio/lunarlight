//! An event as CloudEvents 1.0 writes one, read and written, over the
//! bridge's `cloudevents` module, whose doc writes the parts an event
//! crosses as.

use std::mem::MaybeUninit;

use lunarlight_bridge::cloudevents;

use crate::abi::{
    LunarlightBuffer, LunarlightFailure, LunarlightStatus, answered, bytes, called, place, text,
};

/// The events of the message whose headers are the JSON list of
/// `[name, value]` at `headers` and whose body is at `body`, read within
/// the limits the JSON at `limits` sets: `{ "mode", "events" }`. A document
/// is the body of a message whose one header is its media type.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_cloudevents_received(
    headers: *const u8,
    headers_len: usize,
    body: *const u8,
    body_len: usize,
    limits: *const u8,
    limits_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        // SAFETY: the caller lends `headers_len` bytes at `headers`.
        let headers = unsafe { text(headers, headers_len) }?;
        // SAFETY: the caller lends `body_len` bytes at `body`.
        let body = unsafe { bytes(body, body_len) }?;
        // SAFETY: the caller lends `limits_len` bytes at `limits`.
        let limits = unsafe { text(limits, limits_len) }?;
        Ok(answered(out, cloudevents::received(headers, body, limits)?))
    })
}

/// The parts of the event the JSON at `event` writes as its parts, each
/// held to its rule.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_cloudevents_checked(
    event: *const u8,
    event_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        // SAFETY: the caller lends `event_len` bytes at `event`.
        let event = unsafe { text(event, event_len) }?;
        Ok(answered(out, cloudevents::checked(event)?))
    })
}

/// The message that carries the events the JSON list at `events` writes as
/// their parts, in the mode named at `mode`, `binary`, `structured` or
/// `batched`: `{ "headers", "body" }`, the body in base64.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_cloudevents_message(
    mode: *const u8,
    mode_len: usize,
    events: *const u8,
    events_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        // SAFETY: the caller lends `mode_len` bytes at `mode`.
        let mode = unsafe { text(mode, mode_len) }?;
        // SAFETY: the caller lends `events_len` bytes at `events`.
        let events = unsafe { text(events, events_len) }?;
        Ok(answered(out, cloudevents::message(mode, events)?))
    })
}
