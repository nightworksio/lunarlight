//! What every call shares: versions, buffers, failures and null pointers.

use std::ptr;

use lunarlight_c::abi::{lunarlight_buffer_free, lunarlight_buffer_new, lunarlight_failure_free};
use lunarlight_c::{
    LunarlightBuffer, LunarlightFailure, LunarlightStatus, LunarlightStr, lunarlight_versions,
};
use serde_json::{Value, json};

use super::surface::{self, Out};
use super::{NOWHERE, answered, declined, nowhere, said};

#[test]
fn every_component_carried_is_named_with_the_version_of_the_build() {
    let versions: Value =
        serde_json::from_str(&answered(|out, failure| lunarlight_versions(out, failure)).unwrap())
            .unwrap();
    let version = env!("CARGO_PKG_VERSION");
    let mut carried = vec![];
    for (on, name) in [
        (cfg!(feature = "cassette"), "cassette"),
        (cfg!(feature = "cloudevents"), "cloudevents"),
        (cfg!(feature = "doctor"), "doctor"),
        (cfg!(feature = "egress"), "egress"),
        (cfg!(feature = "hls"), "hls"),
        (cfg!(feature = "http"), "http"),
        (cfg!(feature = "locale"), "locale"),
        (cfg!(feature = "messageformat"), "messageformat"),
        (cfg!(feature = "messageformat-dates"), "messageformat-dates"),
        (cfg!(feature = "messageformat-lists"), "messageformat-lists"),
        (
            cfg!(feature = "messageformat-numbers"),
            "messageformat-numbers",
        ),
        (cfg!(feature = "openid"), "openid"),
        (cfg!(feature = "problem"), "problem"),
        (cfg!(feature = "redact"), "redact"),
        (cfg!(feature = "schedule"), "schedule"),
        (cfg!(feature = "secret"), "secret"),
        (cfg!(feature = "session"), "session"),
        (cfg!(feature = "statement"), "statement"),
        (cfg!(feature = "token"), "token"),
        (cfg!(feature = "trace"), "trace"),
        (cfg!(feature = "webauthn"), "webauthn"),
        (cfg!(feature = "webhook"), "webhook"),
        (cfg!(feature = "webhook-id-token"), "webhook-id-token"),
        (cfg!(feature = "webhook-sign"), "webhook-sign"),
        (cfg!(feature = "zones"), "zones"),
    ] {
        if on {
            carried.push((name.to_owned(), json!(version)));
        }
    }
    assert_eq!(versions, Value::Object(carried.into_iter().collect()));
}

#[test]
fn a_buffer_for_the_host_s_input_is_made_of_zeros_and_freed() {
    let made = surface::called(|out, failure| lunarlight_buffer_new(3, out, failure)).unwrap();
    assert_eq!(surface::bytes(made), [0, 0, 0]);
    let empty = surface::called(|out, failure| lunarlight_buffer_new(0, out, failure)).unwrap();
    assert!(!empty.ptr.is_null(), "an empty answer is not an absent one");
    assert_eq!(surface::bytes_or_none(empty), Some(vec![]));
    let huge = surface::called(|out, failure| lunarlight_buffer_new(usize::MAX, out, failure));
    assert_eq!(
        said(&declined(huge)),
        ("request", "no buffer of that many bytes can be made")
    );
    // SAFETY: a null pointer is nothing to free.
    unsafe { lunarlight_buffer_free(ptr::null_mut(), 0) };
}

#[test]
fn an_answer_with_nowhere_to_go_is_a_request_the_host_wrote_wrong() {
    let refused = nowhere(|failure| lunarlight_versions(None, failure));
    assert_eq!(said(&refused), ("request", NOWHERE));
    assert!(refused.detail.is_empty());
}

#[test]
fn a_call_handed_no_failure_fails_all_the_same() {
    assert_eq!(lunarlight_versions(None, None), LunarlightStatus::Failed);
    let mut out = Out::<LunarlightBuffer>::uninit();
    assert_eq!(
        lunarlight_versions(Some(&mut out), None),
        LunarlightStatus::Done
    );
    // SAFETY: a call that is done wrote its answer.
    let versions = surface::text(unsafe { out.assume_init() });
    assert_eq!(versions, lunarlight_c::versions());
}

#[test]
fn a_failure_freed_holds_nothing_after() {
    let mut failure = Out::uninit();
    assert_eq!(
        lunarlight_versions(None, Some(&mut failure)),
        LunarlightStatus::Failed
    );
    // SAFETY: a call that failed wrote its failure.
    let mut failure = unsafe { failure.assume_init() };
    assert_eq!(surface::kept(failure.kind), "request");
    // SAFETY: the failure is the library's, and is freed once.
    unsafe { lunarlight_failure_free(Some(&mut failure)) };
    assert_eq!(surface::kept(failure.kind), "");
    assert!(
        failure.message.ptr.is_null() && failure.detail.ptr.is_null() && failure.said.ptr.is_null()
    );
    assert_eq!(
        (failure.message.len, failure.detail.len, failure.said.len),
        (0, 0, 0)
    );
    // SAFETY: a failure freed holds nothing, so freeing it again frees
    // nothing.
    unsafe { lunarlight_failure_free(Some(&mut failure)) };
    // SAFETY: a null failure is nothing to free.
    unsafe { lunarlight_failure_free(None) };
}

/// The layout of a failure is the one layout.json writes, in words of a
/// pointer's bytes, which Go and the JVM read it out of the module by.
#[test]
fn a_failure_is_laid_out_as_the_hosts_read_it() {
    let layout: Value = serde_json::from_str(include_str!("../../layout.json")).unwrap();
    let words = |at: &Value| usize::try_from(at.as_u64().unwrap()).unwrap() * size_of::<usize>();
    let failure = &layout["failure"];
    assert_eq!(layout["word"], 4, "a pointer of wasm32 is four bytes");
    assert_eq!(size_of::<LunarlightStr>(), words(&layout["str"]));
    assert_eq!(size_of::<LunarlightBuffer>(), words(&layout["buffer"]));
    assert_eq!(
        std::mem::offset_of!(LunarlightFailure, kind),
        words(&failure["kind"])
    );
    assert_eq!(
        std::mem::offset_of!(LunarlightFailure, message),
        words(&failure["message"])
    );
    assert_eq!(
        std::mem::offset_of!(LunarlightFailure, detail),
        words(&failure["detail"])
    );
    assert_eq!(
        std::mem::offset_of!(LunarlightFailure, said),
        words(&failure["said"])
    );
    assert_eq!(size_of::<LunarlightFailure>(), words(&failure["size"]));
}
