//! `message::Presented::find` answers any `Signature-Input` and `Signature`
//! with a signature or a refusal, and never stops the process: both fields
//! are a stranger's.
//!
//! The input is the two fields, apart by a NUL, and a third part that is
//! sent as a field the signature may cover. What is found is held to what
//! the reader promises: it was read within its bound, the base of a message
//! has one line for each component and one for the parameters, whatever a
//! covered value holds, and the two fields written again are found again as
//! the same signature.

#![no_main]

use jiff::Timestamp;
use libfuzzer_sys::fuzz_target;
use lunarlight_http::Headers;
use lunarlight_signature::message::{
    Component, Demands, MOST_FIELD_BYTES, Message, Pick, Presented, Request,
};

/// A bound a short input reaches.
const TIGHT: usize = 64;

fuzz_target!(|data: &[u8]| {
    let text = String::from_utf8_lossy(data);
    let mut parts = text.splitn(3, '\0');
    let input = parts.next().unwrap_or_default();
    let signature = parts.next().unwrap_or_default();
    let covered = parts.next().unwrap_or_default();
    let headers = Headers::received([
        ("Host", "example.com"),
        ("Date", "Tue, 20 Apr 2021 02:07:55 GMT"),
        ("Content-Type", "application/json"),
        ("X-Covered", covered),
        ("Signature-Input", input),
        ("Signature", signature),
    ]);
    let message = Message::Request(Request {
        method: "POST",
        target: "https://example.com/foo?param=Value&Pet=dog",
        headers: &headers,
    });
    let picks = [Pick::Label("sig"), Pick::Label("a"), Pick::Tag("t")];
    for most in [MOST_FIELD_BYTES, TIGHT] {
        for pick in picks {
            match Presented::find(&headers, pick, most) {
                Ok(shown) => found(&shown, &message, input.len().max(signature.len()), most),
                Err(why) => drop(why.to_string()),
            }
        }
    }
});

/// What a signature that was found is held to.
fn found(shown: &Presented, message: &Message<'_>, longest: usize, most: usize) {
    assert!(longest <= most, "a field past its bound was read");
    let wanted = [Component::Method, Component::field("date")];
    for now in [0, 1_618_884_473, i64::MAX] {
        let now = Timestamp::from_second(now).unwrap_or(Timestamp::MAX);
        if let Err(why) = shown.meets(&Demands::new(&wanted), now) {
            drop(why.to_string());
        }
    }
    match shown.base(message) {
        Ok(base) => {
            let lines = base.expose().split(|byte| *byte == b'\n').count();
            assert_eq!(lines, shown.input().components().len() + 1);
        }
        Err(why) => drop(why.to_string()),
    }
    let Ok(fields) = shown.input().fields(shown.label(), shown.signature()) else {
        return;
    };
    let again = Headers::received(fields.map(|(name, value)| (name.to_owned(), value)));
    let again = Presented::find(&again, Pick::Label(shown.label()), usize::MAX);
    assert_eq!(again.as_ref(), Ok(shown), "what is written is read back");
}
