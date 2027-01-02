//! An event as CloudEvents 1.0 writes one, read and written, over the
//! bridge's `cloudevents` module, whose doc writes the parts an event
//! crosses as.

use std::mem::MaybeUninit;

use lunarlight_bridge::cloudevents;

use crate::abi::{LunarlightBuffer, LunarlightFailure, LunarlightStatus, answered, boundary};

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
    boundary!(failure, place[out], read[text(headers, headers_len), bytes(body, body_len), text(limits, limits_len)] => {
        Ok(answered(out, cloudevents::received(headers, body, limits)?))
    })
}

/// What is answered for each event of the batch the bytes at `document`
/// write in JSON, read within the limits the JSON at `limits` sets, so that
/// one that is none costs no other: `{ "events" }`, each `{ "event" }`, its
/// parts, or `{ "refused" }`, the `kind`, the `message` and the `detail` of
/// why it is none.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_cloudevents_each(
    document: *const u8,
    document_len: usize,
    limits: *const u8,
    limits_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    boundary!(failure, place[out], read[bytes(document, document_len), text(limits, limits_len)] => {
        Ok(answered(out, cloudevents::each(document, limits)?))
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
    boundary!(failure, place[out], read[text(event, event_len)] => {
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
    boundary!(failure, place[out], read[text(mode, mode_len), text(events, events_len)] => {
        Ok(answered(out, cloudevents::message(mode, events)?))
    })
}
