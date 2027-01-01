//! `cloudevents`: each call answered as the bridge answers it, and a
//! request that is no text, a body at null, or an answer with nowhere to
//! go, refused.

use std::ptr;

use lunarlight_bridge::cloudevents as bridge;
use lunarlight_c::cloudevents::{
    lunarlight_cloudevents_checked, lunarlight_cloudevents_each, lunarlight_cloudevents_message,
    lunarlight_cloudevents_received,
};

use super::surface::cloudevents::{checked, each, message, received};
use super::{NOT_UTF8, UNREAD, answered, declined, said, unplaced};

/// The least event, as its parts.
const EVENT: &str = r#"{"id":"1","source":"/s","type":"t"}"#;

/// The header of a message whose body is a document of one event.
const HEADERS: &str = r#"[["content-type","application/cloudevents+json"]]"#;

/// The document of the least event.
const DOCUMENT: &[u8] = br#"{"specversion":"1.0","id":"1","source":"/s","type":"t"}"#;

#[test]
fn each_call_answers_as_the_bridge_s() {
    let read = received(HEADERS, DOCUMENT, "{}");
    assert!(read.is_ok());
    assert_eq!(read, bridge::received(HEADERS, DOCUMENT, "{}"));
    let refused = received(HEADERS, b"", "{}");
    assert!(refused.is_err());
    assert_eq!(refused, bridge::received(HEADERS, b"", "{}"));

    let batch = [b"[", DOCUMENT, b",1]"].concat();
    let judged = each(&batch, "{}");
    assert!(judged.is_ok());
    assert_eq!(judged, bridge::each(&batch, "{}"));
    assert_eq!(each(b"1", "{}"), bridge::each(b"1", "{}"));

    assert_eq!(checked(EVENT), Ok(EVENT.to_owned()));
    let unnamed = r#"{"id":"","source":"/s","type":"t"}"#;
    assert_eq!(checked(unnamed), bridge::checked(unnamed));

    let events = format!("[{EVENT}]");
    for mode in ["binary", "structured", "batched", "whole"] {
        assert_eq!(message(mode, &events), bridge::message(mode, &events));
    }
}

#[test]
fn a_request_that_is_no_text_is_refused() {
    let (bad, bad_len) = (NOT_UTF8.as_ptr(), NOT_UTF8.len());
    let (empty, limits) = ("[]", "{}");
    let refused = [
        answered(|out, failure| {
            let (at, len) = (limits.as_ptr(), limits.len());
            // SAFETY: the bytes are lent for the call.
            unsafe { lunarlight_cloudevents_received(bad, bad_len, at, len, at, len, out, failure) }
        }),
        answered(|out, failure| {
            let (at, len) = (empty.as_ptr(), empty.len());
            // SAFETY: the bytes are lent for the call.
            unsafe { lunarlight_cloudevents_received(at, len, at, len, bad, bad_len, out, failure) }
        }),
        answered(|out, failure| {
            let (at, len) = (empty.as_ptr(), empty.len());
            // SAFETY: the bytes are lent for the call.
            unsafe { lunarlight_cloudevents_each(at, len, bad, bad_len, out, failure) }
        }),
        answered(|out, failure| {
            // SAFETY: the bytes are lent for the call.
            unsafe { lunarlight_cloudevents_checked(bad, bad_len, out, failure) }
        }),
        answered(|out, failure| {
            let (at, len) = (empty.as_ptr(), empty.len());
            // SAFETY: the bytes are lent for the call.
            unsafe { lunarlight_cloudevents_message(bad, bad_len, at, len, out, failure) }
        }),
        answered(|out, failure| {
            let (at, len) = (empty.as_ptr(), empty.len());
            // SAFETY: the bytes are lent for the call.
            unsafe { lunarlight_cloudevents_message(at, len, bad, bad_len, out, failure) }
        }),
    ];
    for refused in refused {
        assert_eq!(said(&declined(refused)), UNREAD);
    }
}

#[test]
fn a_body_of_a_length_at_null_is_refused() {
    let refused = answered(|out, failure| {
        let (at, len) = (HEADERS.as_ptr(), HEADERS.len());
        // SAFETY: the headers are lent for the call, and the body is null.
        unsafe { lunarlight_cloudevents_received(at, len, ptr::null(), 1, at, 0, out, failure) }
    });
    assert_eq!(
        said(&declined(refused)),
        ("request", "a pointer to bytes of a length above 0 is null")
    );
}

#[test]
fn an_answer_with_nowhere_to_go_is_refused() {
    let (at, len) = (NOT_UTF8.as_ptr(), NOT_UTF8.len());
    unplaced(|failure| {
        // SAFETY: the bytes are lent for the call.
        unsafe { lunarlight_cloudevents_received(at, len, at, len, at, len, None, failure) }
    });
    unplaced(|failure| {
        // SAFETY: the bytes are lent for the call.
        unsafe { lunarlight_cloudevents_each(at, len, at, len, None, failure) }
    });
    unplaced(|failure| {
        // SAFETY: the bytes are lent for the call.
        unsafe { lunarlight_cloudevents_checked(at, len, None, failure) }
    });
    unplaced(|failure| {
        // SAFETY: the bytes are lent for the call.
        unsafe { lunarlight_cloudevents_message(at, len, at, len, None, failure) }
    });
}
