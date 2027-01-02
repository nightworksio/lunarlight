//! What stands around a refusal of a service a job asks: what it answered,
//! as every client says it, and why nothing answered.

use lunarlight_http::base::Fault;
use lunarlight_http::{CallError, CallKind, ServiceAnswer};

/// Which of a refusal's kinds `call` is: `too_long` where the answer was
/// longer than was read, `unanswered` where it was no JSON, and `refused`
/// where its status was no success, or for a kind `http` adds.
pub(crate) fn called<K>(call: &CallError, too_long: K, unanswered: K, refused: K) -> K {
    match call.reason() {
        CallKind::TooLong => too_long,
        CallKind::NotJson => unanswered,
        _ => refused,
    }
}

/// `what`, with the fault of the address it is about after it, where one is
/// known.
pub(crate) fn faulted(
    what: lunarlight_said::Message<'static>,
    fault: Option<Fault>,
) -> lunarlight_said::Message<'static> {
    match fault {
        Some(fault) => lunarlight_said::joined::because(&what, &fault).into_owned(),
        None => what,
    }
}

/// `what`, with what the service answered around it: the limit an answer too
/// long was read within, the status, and what it said where it said anything.
pub(crate) fn answered(
    what: &lunarlight_said::Message<'static>,
    answer: &ServiceAnswer,
) -> lunarlight_said::Message<'static> {
    answer.quoted_after(&answer.around(what))
}

/// `what`, with how far the request got that nothing answered.
pub(crate) fn unanswered(
    what: lunarlight_said::Message<'static>,
    answer: &ServiceAnswer,
) -> lunarlight_said::Message<'static> {
    match answer.unanswered_by() {
        Some(http) => lunarlight_said::joined::because(&what, http).into_owned(),
        None => what,
    }
}
