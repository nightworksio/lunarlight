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
#[cfg(all(test, feature = "cassette"))]
mod cassette;
#[cfg(all(test, feature = "doctor"))]
mod doctor;
#[cfg(all(test, feature = "egress"))]
mod egress;
#[cfg(all(test, feature = "locale"))]
mod locale;
#[cfg(all(test, feature = "messageformat"))]
mod messageformat;
#[cfg(all(test, feature = "problem"))]
mod problem;
#[cfg(all(test, feature = "redact"))]
mod redact;
#[cfg(all(test, feature = "secret"))]
mod secret;
#[cfg(all(test, feature = "statement"))]
mod statement;
#[cfg(all(
    test,
    any(
        feature = "cassette",
        feature = "egress",
        feature = "messageformat",
        feature = "webhook"
    )
))]
mod task;
#[cfg(all(test, feature = "webhook"))]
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
#[cfg(test)]
const UNREAD: (&str, &str) = ("request", "the text is not UTF-8");
