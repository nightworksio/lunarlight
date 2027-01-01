//! `hls`: each call answered as the bridge answers it, a secret an address
//! carries lent as a handle, and a text that is none, or an answer with
//! nowhere to go, refused.

use std::ptr;

use lunarlight_bridge::hls as bridge;
use lunarlight_bridge::secret::Secret as Held;
use lunarlight_c::hls::{
    lunarlight_hls_every, lunarlight_hls_read, lunarlight_hls_rewrite,
    lunarlight_hls_rewrite_every, lunarlight_hls_value,
};

use super::surface::called;
use super::surface::hls::{every, read, rewrite, rewrite_every, value};
use super::surface::secret::Secret;
use super::{NOT_UTF8, UNREAD, declined, said, unplaced};

const PLAYLIST: &[u8] = b"#EXTM3U\n#EXTINF:6,\nseg.ts\n";

#[test]
fn each_call_answers_as_the_bridge_s() {
    let signed = r#"{ "address": [{ "plain": "https://a.example/p?t=" }, { "secret": 0 }] }"#;
    let (secret, held) = (Secret::new(b"hunter2", None), Held::new(b"hunter2", None));
    for bytes in [PLAYLIST, b"hush"] {
        assert_eq!(
            read(bytes, signed, &[&secret]),
            bridge::read(bytes, signed, &[&held])
        );
    }
    for bytes in [PLAYLIST, b"\xff"] {
        assert_eq!(
            every(bytes, signed, &[&secret]),
            bridge::every(bytes, signed, &[&held])
        );
    }
    let replace = r#"[[{ "plain": "app://seg?t=" }, { "secret": 0 }]]"#;
    for replace in [replace, "[]"] {
        assert_eq!(
            rewrite(PLAYLIST, signed, replace, &[&secret]),
            bridge::rewrite(PLAYLIST, signed, replace, &[&held])
        );
        assert_eq!(
            rewrite_every(PLAYLIST, signed, replace, &[&secret]),
            bridge::rewrite_every(PLAYLIST, signed, replace, &[&held])
        );
    }
    for written in ["640x360", "a b"] {
        assert_eq!(value(written), bridge::value(written));
    }
}

#[test]
fn a_text_that_is_none_is_refused() {
    let (none, none_len) = (NOT_UTF8.as_ptr(), NOT_UTF8.len());
    let options = declined(called(|out, failure| {
        // SAFETY: the options are lent for the call.
        unsafe { lunarlight_hls_read(none, 0, none, none_len, ptr::null(), 0, out, failure) }
    }));
    assert_eq!(said(&options), UNREAD);
    let options = declined(called(|out, failure| {
        // SAFETY: the options are lent for the call.
        unsafe { lunarlight_hls_every(none, 0, none, none_len, ptr::null(), 0, out, failure) }
    }));
    assert_eq!(said(&options), UNREAD);
    for rewrite in [lunarlight_hls_rewrite, lunarlight_hls_rewrite_every] {
        for (options_len, replace_len) in [(none_len, 0), (0, none_len)] {
            let refused = declined(called(|out, failure| {
                // SAFETY: both texts are lent for the call.
                unsafe {
                    rewrite(
                        none,
                        0,
                        none,
                        options_len,
                        none,
                        replace_len,
                        ptr::null(),
                        0,
                        out,
                        failure,
                    )
                }
            }));
            assert_eq!(said(&refused), UNREAD);
        }
    }
    let value = declined(called(|out, failure| {
        // SAFETY: the value is lent for the call.
        unsafe { lunarlight_hls_value(none, none_len, out, failure) }
    }));
    assert_eq!(said(&value), UNREAD);
}

#[test]
fn an_answer_with_nowhere_to_go_is_refused() {
    let (none, none_len) = (NOT_UTF8.as_ptr(), NOT_UTF8.len());
    unplaced(|failure| {
        // SAFETY: the options are lent for the call.
        unsafe { lunarlight_hls_read(none, 0, none, none_len, ptr::null(), 0, None, failure) }
    });
    unplaced(|failure| {
        // SAFETY: the options are lent for the call.
        unsafe { lunarlight_hls_every(none, 0, none, none_len, ptr::null(), 0, None, failure) }
    });
    for rewrite in [lunarlight_hls_rewrite, lunarlight_hls_rewrite_every] {
        unplaced(|failure| {
            // SAFETY: the options are lent for the call.
            unsafe {
                rewrite(
                    none,
                    0,
                    none,
                    none_len,
                    none,
                    0,
                    ptr::null(),
                    0,
                    None,
                    failure,
                )
            }
        });
    }
    unplaced(|failure| {
        // SAFETY: the value is lent for the call.
        unsafe { lunarlight_hls_value(none, none_len, None, failure) }
    });
}
