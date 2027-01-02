//! `session`: each call answered as the bridge answers it, an id drawn
//! handed back as a handle in a list, and a text that is none, or an answer
//! with nowhere to go, refused.

use std::ptr;

use lunarlight_bridge::secret::Secret as Held;
use lunarlight_bridge::session as bridge;
use lunarlight_c::session::{
    lunarlight_session_check, lunarlight_session_draw, lunarlight_session_key,
    lunarlight_session_standing,
};

use super::surface::secret::{Secret, made};
use super::surface::session::{check, draw, key, standing};
use super::surface::{Out, called};
use super::{NOT_UTF8, NOWHERE, UNREAD, declined, said, unplaced};

/// A check of a form posted from no other site, its token the secret at 0
/// and the one presented that at `presented`.
fn posted(presented: &str) -> String {
    format!(
        r#"{{ "origins": ["https://notes.example"], "method": "POST", "site": null, "origin": null, "form": {{ "expected": {{ "secret": 0 }}, "presented": {presented} }} }}"#
    )
}

#[test]
fn each_call_answers_as_the_bridge_s() {
    for random in [[7; 32].as_slice(), &[7; 31]] {
        let drawn = draw(random).map(|answer| {
            let ids: Vec<Vec<u8>> = answer.secrets().iter().map(Secret::expose).collect();
            (answer.json().to_owned(), ids)
        });
        let held = bridge::draw(random).map(|answer| {
            let ids: Vec<Vec<u8>> = answer
                .secrets()
                .iter()
                .map(|id| id.expose().to_vec())
                .collect();
            (answer.json().to_owned(), ids)
        });
        assert_eq!(drawn, held);
    }
    let (id, held) = (Secret::new(b"an id", None), Held::new(b"an id", None));
    for request in [r#"{ "presented": { "secret": 0 } }"#, "{}"] {
        assert_eq!(key(request, &[&id]), bridge::key(request, &[&held]));
    }
    let judged = r#"{ "created": { "milliseconds": 0 }, "seen": { "milliseconds": 10000 }, "now": { "milliseconds": 20000 }, "idle": 5 }"#;
    for request in [judged, "{}"] {
        assert_eq!(standing(request), bridge::standing(request));
    }
    let (other, other_held) = (Secret::new(b"other", None), Held::new(b"other", None));
    for presented in [r#"{ "secret": 0 }"#, r#"{ "secret": 1 }"#] {
        assert_eq!(
            check(&posted(presented), &[&id, &other]),
            bridge::check(&posted(presented), &[&held, &other_held])
        );
    }
}

#[test]
fn a_text_that_is_none_is_refused() {
    let (none, none_len) = (NOT_UTF8.as_ptr(), NOT_UTF8.len());
    let keyed = declined(called(|out, failure| {
        // SAFETY: the request is lent for the call.
        unsafe { lunarlight_session_key(none, none_len, ptr::null(), 0, out, failure) }
    }));
    assert_eq!(said(&keyed), UNREAD);
    let judged = declined(called(|out, failure| {
        // SAFETY: the request is lent for the call.
        unsafe { lunarlight_session_standing(none, none_len, out, failure) }
    }));
    assert_eq!(said(&judged), UNREAD);
    let checked = declined(called(|out, failure| {
        // SAFETY: the request is lent for the call.
        unsafe { lunarlight_session_check(none, none_len, ptr::null(), 0, out, failure) }
    }));
    assert_eq!(said(&checked), UNREAD);
}

#[test]
fn an_answer_with_nowhere_to_go_is_refused() {
    let random = [7; 32];
    unplaced(|failure| {
        let mut secrets = Out::uninit();
        // SAFETY: the bytes are lent for the call.
        unsafe {
            lunarlight_session_draw(
                random.as_ptr(),
                random.len(),
                None,
                Some(&mut secrets),
                failure,
            )
        }
    });
    let unlisted = declined(made(|out, _, failure| {
        // SAFETY: the bytes are lent for the call.
        unsafe { lunarlight_session_draw(random.as_ptr(), random.len(), out, None, failure) }
    }));
    assert_eq!(said(&unlisted), ("request", NOWHERE));
    unplaced(|failure| {
        // SAFETY: the request is lent for the call.
        unsafe { lunarlight_session_key(NOT_UTF8.as_ptr(), 2, ptr::null(), 0, None, failure) }
    });
    unplaced(|failure| {
        // SAFETY: the request is lent for the call.
        unsafe { lunarlight_session_standing(NOT_UTF8.as_ptr(), 2, None, failure) }
    });
    unplaced(|failure| {
        // SAFETY: the request is lent for the call.
        unsafe { lunarlight_session_check(NOT_UTF8.as_ptr(), 2, ptr::null(), 0, None, failure) }
    });
}
