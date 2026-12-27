//! `http`: each call answered as the bridge answers it, and a request that
//! is no text, or an answer with nowhere to go, refused.

use lunarlight_bridge::http as bridge;
use lunarlight_c::http::{
    lunarlight_http_answer_range, lunarlight_http_read_content_range, lunarlight_http_read_range,
    lunarlight_http_received_range, lunarlight_http_write_range,
};

use super::surface::called;
use super::surface::http::{
    answer_range, read_content_range, read_range, received_range, write_range,
};
use super::{NOT_UTF8, UNREAD, declined, said, unplaced};

#[test]
fn each_call_answers_as_the_bridge_s() {
    for ranges in [r#"[{ "first": "5" }]"#, "[]"] {
        assert_eq!(write_range(ranges), bridge::write_range(ranges));
    }
    for field in ["bytes=5-", "bytes=x"] {
        assert_eq!(read_range(field), bridge::read_range(field));
    }
    for field in ["bytes 5-9/10", "bytes 5-9/5"] {
        assert_eq!(read_content_range(field), bridge::read_content_range(field));
    }
    let request = r#"{ "method": "GET", "headers": [["range", "bytes=5-"]], "length": "10" }"#;
    for request in [request, "{}"] {
        assert_eq!(answer_range(request), bridge::answer_range(request));
    }
    let came =
        r#"{ "asked": "bytes=5-", "status": 206, "headers": [["content-range", "bytes 5-9/10"]] }"#;
    for came in [
        came,
        r#"{ "asked": "bytes=5-", "status": 200, "headers": [] }"#,
    ] {
        assert_eq!(received_range(came), bridge::received_range(came));
    }
}

#[test]
fn a_text_that_is_none_or_an_answer_with_nowhere_to_go_is_refused() {
    for call in [
        lunarlight_http_write_range,
        lunarlight_http_read_range,
        lunarlight_http_read_content_range,
        lunarlight_http_answer_range,
        lunarlight_http_received_range,
    ] {
        let unread = declined(called(|out, failure| {
            // SAFETY: the bytes are lent for the call.
            unsafe { call(NOT_UTF8.as_ptr(), NOT_UTF8.len(), out, failure) }
        }));
        assert_eq!(said(&unread), UNREAD);
        unplaced(|failure| {
            // SAFETY: the bytes are lent for the call.
            unsafe { call(NOT_UTF8.as_ptr(), NOT_UTF8.len(), None, failure) }
        });
    }
}
