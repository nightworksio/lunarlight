//! The `call/<vendor>/…` cases: each names its call by `input`'s `call`,
//! and the module that answers it is found by asking `posting.rs`,
//! `acting.rs`, `reading.rs`, `placing.rs` and `inbound.rs`, in that order. The first
//! that knows the call answers it, and a call none of them knows fails the
//! case, so that a vector is never passed over unread.

use serde_json::Value as Json;

use crate::{acting, inbound, placing, posting, reading};

/// A `call/` case's answer: `{ "ok": … }`, or an error as every case
/// writes one.
pub(crate) fn answer(input: &Json) -> Json {
    let name = input
        .get("call")
        .and_then(Json::as_str)
        .expect("a call/ case names its call");
    posting::call(name, input)
        .or_else(|| acting::call(name, input))
        .or_else(|| reading::call(name, input))
        .or_else(|| placing::call(name, input))
        .or_else(|| inbound::call(name, input))
        .unwrap_or_else(|| panic!("no package answers the call {name}"))
}
