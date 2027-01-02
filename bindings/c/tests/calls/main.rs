//! Each function of the C ABI called as a C caller calls it: what each
//! answers that the vectors do not ask, a null pointer where a handle or an
//! answer is wanted, a text that is not UTF-8, and every buffer, failure and
//! handle freed with the function that frees it. Miri runs these, and
//! finds undefined behaviour in what the unsafe blocks read and free.

#[cfg(test)]
#[path = "../surface/mod.rs"]
mod surface;

#[cfg(test)]
mod abi;
#[cfg(test)]
#[cfg(feature = "cassette")]
mod cassette;
#[cfg(test)]
#[cfg(feature = "cloudevents")]
mod cloudevents;
#[cfg(test)]
#[cfg(feature = "doctor")]
mod doctor;
#[cfg(test)]
#[cfg(feature = "egress")]
mod egress;
#[cfg(test)]
#[cfg(feature = "hls")]
mod hls;
#[cfg(test)]
#[cfg(feature = "http")]
mod http;
#[cfg(test)]
#[cfg(feature = "locale")]
mod locale;
#[cfg(test)]
#[cfg(feature = "messageformat")]
mod messageformat;
#[cfg(test)]
mod nulls;
#[cfg(test)]
#[cfg(feature = "openid")]
mod openid;
#[cfg(test)]
#[cfg(feature = "problem")]
mod problem;
#[cfg(test)]
#[cfg(feature = "redact")]
mod redact;
#[cfg(test)]
#[cfg(feature = "schedule")]
mod schedule;
#[cfg(test)]
#[cfg(feature = "secret")]
mod secret;
#[cfg(test)]
#[cfg(feature = "session")]
mod session;
#[cfg(test)]
#[cfg(feature = "statement")]
mod statement;
#[cfg(test)]
#[cfg(any(
    feature = "cassette",
    feature = "egress",
    feature = "messageformat",
    feature = "webhook"
))]
mod task;
#[cfg(test)]
#[cfg(feature = "token")]
mod token;
#[cfg(test)]
#[cfg(feature = "trace")]
mod trace;
#[cfg(test)]
#[cfg(feature = "webauthn")]
mod webauthn;
#[cfg(test)]
#[cfg(feature = "webhook")]
mod webhook;

#[cfg(test)]
use lunarlight_bridge::Failure;
#[cfg(test)]
use lunarlight_c::{LunarlightBuffer, LunarlightFailure, LunarlightStatus};

#[cfg(test)]
use surface::Out;

/// The kind and the message of `failure`.
#[cfg(test)]
fn said(failure: &Failure) -> (&str, &str) {
    (failure.kind, &failure.message)
}

/// What a call answers where the pointer its answer is written to is null:
/// it fails, and says so.
#[cfg(test)]
fn nowhere(call: impl FnOnce(Option<&mut Out<LunarlightFailure>>) -> LunarlightStatus) -> Failure {
    surface::checked(call).unwrap_err()
}

/// The instant `milliseconds` after the Unix epoch.
#[cfg(test)]
#[cfg(feature = "redact")]
fn at(milliseconds: i64) -> surface::Instant {
    surface::Instant::of(milliseconds).unwrap()
}

/// The message of a failure of a call whose answer has nowhere to go.
#[cfg(test)]
const NOWHERE: &str = "the pointer the answer is written to is null";

/// The text the library handed over in a buffer it wrote.
#[cfg(test)]
fn answered(
    call: impl FnOnce(
        Option<&mut Out<LunarlightBuffer>>,
        Option<&mut Out<LunarlightFailure>>,
    ) -> LunarlightStatus,
) -> Result<String, Failure> {
    surface::called(call).map(surface::text)
}

/// The failure a call that must fail wrote, whatever it would answer.
#[cfg(test)]
fn declined<T>(result: Result<T, Failure>) -> Failure {
    match result {
        Ok(_) => panic!("the call answered, where it is refused"),
        Err(failure) => failure,
    }
}

/// Bytes that are not UTF-8.
#[cfg(test)]
const NOT_UTF8: &[u8] = b"\xff\xfe";

/// What a call lent a text that is not UTF-8 is refused with.
#[cfg(any(
    feature = "cloudevents",
    feature = "doctor",
    feature = "egress",
    feature = "hls",
    feature = "http",
    feature = "problem",
    feature = "schedule",
    feature = "session",
    feature = "token",
    feature = "trace",
    feature = "webauthn"
))]
const UNREAD: (&str, &str) = ("request", "the text is not UTF-8");

/// Asserts that `call`, whose answer has nowhere to go, is refused for
/// that before it reads or does anything else: whatever else it is lent.
#[cfg(test)]
fn unplaced(call: impl FnOnce(Option<&mut Out<LunarlightFailure>>) -> LunarlightStatus) {
    assert_eq!(said(&nowhere(call)), ("request", NOWHERE));
}

/// Asserts that `call`, lent a null where the handle named `what` is
/// wanted, is refused for that, and names it.
#[cfg(any(
    feature = "cassette",
    feature = "doctor",
    feature = "egress",
    feature = "locale",
    feature = "messageformat",
    feature = "schedule",
    feature = "secret"
))]
fn unheld<T>(
    what: &str,
    call: impl FnOnce(Option<&mut Out<T>>, Option<&mut Out<LunarlightFailure>>) -> LunarlightStatus,
) {
    let refused = declined(surface::called(call));
    assert_eq!(
        said(&refused),
        ("request", format!("{what} is null").as_str())
    );
}
