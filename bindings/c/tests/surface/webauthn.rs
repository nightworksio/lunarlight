//! The bridge's `webauthn` module, through the C ABI.

use lunarlight_c::webauthn::{
    lunarlight_webauthn_begin_authentication, lunarlight_webauthn_begin_registration,
    lunarlight_webauthn_ceremony, lunarlight_webauthn_configuration,
    lunarlight_webauthn_finish_authentication, lunarlight_webauthn_finish_registration,
    lunarlight_webauthn_record,
};

use super::{Failure, called, checked, text};

pub fn configuration(configuration: &str) -> Result<(), Failure> {
    checked(|failure| {
        // SAFETY: the configuration is lent for the call.
        unsafe {
            lunarlight_webauthn_configuration(configuration.as_ptr(), configuration.len(), failure)
        }
    })
}

pub fn begin_registration(request: &str, random: &[u8]) -> Result<String, Failure> {
    called(|out, failure| {
        // SAFETY: the request and the bytes are lent for the call.
        unsafe {
            lunarlight_webauthn_begin_registration(
                request.as_ptr(),
                request.len(),
                random.as_ptr(),
                random.len(),
                out,
                failure,
            )
        }
    })
    .map(text)
}

pub fn begin_authentication(request: &str, random: &[u8]) -> Result<String, Failure> {
    called(|out, failure| {
        // SAFETY: the request and the bytes are lent for the call.
        unsafe {
            lunarlight_webauthn_begin_authentication(
                request.as_ptr(),
                request.len(),
                random.as_ptr(),
                random.len(),
                out,
                failure,
            )
        }
    })
    .map(text)
}

pub fn finish_registration(request: &str) -> Result<String, Failure> {
    called(|out, failure| {
        // SAFETY: the text is lent for the call.
        unsafe {
            lunarlight_webauthn_finish_registration(request.as_ptr(), request.len(), out, failure)
        }
    })
    .map(text)
}

pub fn finish_authentication(request: &str) -> Result<String, Failure> {
    called(|out, failure| {
        // SAFETY: the text is lent for the call.
        unsafe {
            lunarlight_webauthn_finish_authentication(request.as_ptr(), request.len(), out, failure)
        }
    })
    .map(text)
}

pub fn record(json: &str) -> Result<String, Failure> {
    called(|out, failure| {
        // SAFETY: the text is lent for the call.
        unsafe { lunarlight_webauthn_record(json.as_ptr(), json.len(), out, failure) }
    })
    .map(text)
}

pub fn ceremony(json: &str) -> Result<String, Failure> {
    called(|out, failure| {
        // SAFETY: the text is lent for the call.
        unsafe { lunarlight_webauthn_ceremony(json.as_ptr(), json.len(), out, failure) }
    })
    .map(text)
}
