//! What stands around a refusal of a service a job asks: the status, what
//! the service said, the limit an answer was read within, and why nothing
//! answered.

use lunarlight_http::base::Fault;
use lunarlight_http::{CallError, CallKind, ServiceAnswer};

use crate::messages;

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

/// `what`, with what the service answered after it: the status, and what it
/// said where it said anything.
pub(crate) fn refused_with(
    mut what: lunarlight_said::Message<'static>,
    answer: &ServiceAnswer,
) -> lunarlight_said::Message<'static> {
    if let Some(status) = answer.status() {
        what = messages::part_status(&what, status).into_owned();
    }
    match answer.said().filter(|said| !said.as_str().is_empty()) {
        Some(said) => messages::part_said(&what, said.as_str()).into_owned(),
        None => what,
    }
}

/// `what`, with the limit an answer too long was read within, where it names
/// one.
pub(crate) fn limited(
    what: lunarlight_said::Message<'static>,
    answer: &ServiceAnswer,
) -> lunarlight_said::Message<'static> {
    match answer.most() {
        Some(most) => messages::part_limit(&what, most).into_owned(),
        None => what,
    }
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
