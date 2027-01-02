//! `webauthn`: each call answered as the bridge answers it, and a text that
//! is none, or an answer with nowhere to go, refused.

use lunarlight_bridge::webauthn as bridge;
use lunarlight_c::webauthn::{
    lunarlight_webauthn_begin_authentication, lunarlight_webauthn_begin_registration,
    lunarlight_webauthn_ceremony, lunarlight_webauthn_configuration,
    lunarlight_webauthn_finish_authentication, lunarlight_webauthn_finish_registration,
    lunarlight_webauthn_record,
};

use super::surface::webauthn::{
    begin_authentication, begin_registration, ceremony, configuration, finish_authentication,
    finish_registration, record,
};
use super::surface::{called, checked};
use super::{NOT_UTF8, UNREAD, declined, said, unplaced};

/// A relying party with every default.
const CONFIGURATION: &str =
    r#"{"id":"example.test","name":"Example","origins":["https://example.test"]}"#;

/// `fields` of a request, beside the configuration and the time.
fn asked(fields: &str) -> String {
    format!(
        r#"{{"configuration":{},"now":{{"milliseconds":1800000000000}}{fields}}}"#,
        serde_json::to_string(CONFIGURATION).unwrap()
    )
}

#[test]
fn each_call_answers_as_the_bridge_s() {
    for written in [CONFIGURATION, "{}"] {
        assert_eq!(configuration(written), bridge::configuration(written));
    }
    let registering = asked(r#","user":{"id":[1,2,3],"name":"ada","display_name":"Ada"}"#);
    for random in [[7; 32].as_slice(), &[7; 31]] {
        assert_eq!(
            begin_registration(&registering, random),
            bridge::begin_registration(&registering, random)
        );
        assert_eq!(
            begin_authentication(&asked(""), random),
            bridge::begin_authentication(&asked(""), random)
        );
    }
    let begun: serde_json::Value =
        serde_json::from_str(&begin_registration(&registering, &[7; 32]).unwrap()).unwrap();
    let kept = begun["ceremony"].as_str().unwrap();
    for written in [kept, "{}"] {
        assert_eq!(ceremony(written), bridge::ceremony(written));
        assert_eq!(record(written), bridge::record(written));
    }
    let finishing = asked(&format!(
        r#","ceremony":{},"response":"{{}}""#,
        serde_json::to_string(kept).unwrap()
    ));
    for request in [finishing.as_str(), "{}"] {
        assert_eq!(
            finish_registration(request),
            bridge::finish_registration(request)
        );
    }
    let signing_in = asked(&format!(
        r#","ceremony":{},"response":"{{}}","record":"{{}}""#,
        serde_json::to_string(kept).unwrap()
    ));
    for request in [signing_in.as_str(), "{}"] {
        assert_eq!(
            finish_authentication(request),
            bridge::finish_authentication(request)
        );
    }
}

#[test]
fn a_text_that_is_none_is_refused() {
    let (none, none_len) = (NOT_UTF8.as_ptr(), NOT_UTF8.len());
    let configured = checked(|failure| {
        // SAFETY: the configuration is lent for the call.
        unsafe { lunarlight_webauthn_configuration(none, none_len, failure) }
    });
    assert_eq!(said(&declined(configured)), UNREAD);
    for begin in [
        lunarlight_webauthn_begin_registration,
        lunarlight_webauthn_begin_authentication,
    ] {
        let refused = declined(called(|out, failure| {
            // SAFETY: the request is lent for the call.
            unsafe { begin(none, none_len, none, 0, out, failure) }
        }));
        assert_eq!(said(&refused), UNREAD);
    }
    for read in [
        lunarlight_webauthn_finish_registration,
        lunarlight_webauthn_finish_authentication,
        lunarlight_webauthn_record,
        lunarlight_webauthn_ceremony,
    ] {
        let refused = declined(called(|out, failure| {
            // SAFETY: the text is lent for the call.
            unsafe { read(none, none_len, out, failure) }
        }));
        assert_eq!(said(&refused), UNREAD);
    }
}

#[test]
fn an_answer_with_nowhere_to_go_is_refused() {
    let (none, none_len) = (NOT_UTF8.as_ptr(), NOT_UTF8.len());
    for begin in [
        lunarlight_webauthn_begin_registration,
        lunarlight_webauthn_begin_authentication,
    ] {
        unplaced(|failure| {
            // SAFETY: the request is lent for the call.
            unsafe { begin(none, none_len, none, 0, None, failure) }
        });
    }
    for read in [
        lunarlight_webauthn_finish_registration,
        lunarlight_webauthn_finish_authentication,
        lunarlight_webauthn_record,
        lunarlight_webauthn_ceremony,
    ] {
        unplaced(|failure| {
            // SAFETY: the text is lent for the call.
            unsafe { read(none, none_len, None, failure) }
        });
    }
}
