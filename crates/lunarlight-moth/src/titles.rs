//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::Sentence;

/// The name of the HTTP status 400, as the title of an answer. A browser shows it in English.
///
/// `moth.title.bad_request`
pub(crate) const fn title_bad_request() -> Sentence<'static> {
    Sentence::plain("moth.title.bad_request", "Bad Request")
}

/// The name of the HTTP status 401, as the title of an answer. A browser shows it in English.
///
/// `moth.title.unauthorized`
pub(crate) const fn title_unauthorized() -> Sentence<'static> {
    Sentence::plain("moth.title.unauthorized", "Unauthorized")
}

/// The name of the HTTP status 402, as the title of an answer. A browser shows it in English.
///
/// `moth.title.payment_required`
pub(crate) const fn title_payment_required() -> Sentence<'static> {
    Sentence::plain("moth.title.payment_required", "Payment Required")
}

/// The name of the HTTP status 403, as the title of an answer. A browser shows it in English.
///
/// `moth.title.forbidden`
pub(crate) const fn title_forbidden() -> Sentence<'static> {
    Sentence::plain("moth.title.forbidden", "Forbidden")
}

/// The name of the HTTP status 404, as the title of an answer. A browser shows it in English.
///
/// `moth.title.not_found`
pub(crate) const fn title_not_found() -> Sentence<'static> {
    Sentence::plain("moth.title.not_found", "Not Found")
}

/// The name of the HTTP status 405, as the title of an answer. A browser shows it in English.
///
/// `moth.title.method_not_allowed`
pub(crate) const fn title_method_not_allowed() -> Sentence<'static> {
    Sentence::plain("moth.title.method_not_allowed", "Method Not Allowed")
}

/// The name of the HTTP status 406, as the title of an answer. A browser shows it in English.
///
/// `moth.title.not_acceptable`
pub(crate) const fn title_not_acceptable() -> Sentence<'static> {
    Sentence::plain("moth.title.not_acceptable", "Not Acceptable")
}

/// The name of the HTTP status 408, as the title of an answer. A browser shows it in English.
///
/// `moth.title.request_timeout`
pub(crate) const fn title_request_timeout() -> Sentence<'static> {
    Sentence::plain("moth.title.request_timeout", "Request Timeout")
}

/// The name of the HTTP status 409, as the title of an answer. A browser shows it in English.
///
/// `moth.title.conflict`
pub(crate) const fn title_conflict() -> Sentence<'static> {
    Sentence::plain("moth.title.conflict", "Conflict")
}

/// The name of the HTTP status 410, as the title of an answer. A browser shows it in English.
///
/// `moth.title.gone`
pub(crate) const fn title_gone() -> Sentence<'static> {
    Sentence::plain("moth.title.gone", "Gone")
}

/// The name of the HTTP status 411, as the title of an answer. A browser shows it in English.
///
/// `moth.title.length_required`
pub(crate) const fn title_length_required() -> Sentence<'static> {
    Sentence::plain("moth.title.length_required", "Length Required")
}

/// The name of the HTTP status 412, as the title of an answer. A browser shows it in English.
///
/// `moth.title.precondition_failed`
pub(crate) const fn title_precondition_failed() -> Sentence<'static> {
    Sentence::plain("moth.title.precondition_failed", "Precondition Failed")
}

/// The name of the HTTP status 413, as the title of an answer. A browser shows it in English.
///
/// `moth.title.payload_too_large`
pub(crate) const fn title_payload_too_large() -> Sentence<'static> {
    Sentence::plain("moth.title.payload_too_large", "Payload Too Large")
}

/// The name of the HTTP status 414, as the title of an answer. A browser shows it in English.
///
/// `moth.title.uri_too_long`
pub(crate) const fn title_uri_too_long() -> Sentence<'static> {
    Sentence::plain("moth.title.uri_too_long", "URI Too Long")
}

/// The name of the HTTP status 415, as the title of an answer. A browser shows it in English.
///
/// `moth.title.unsupported_media_type`
pub(crate) const fn title_unsupported_media_type() -> Sentence<'static> {
    Sentence::plain("moth.title.unsupported_media_type", "Unsupported Media Type")
}

/// The name of the HTTP status 416, as the title of an answer. A browser shows it in English.
///
/// `moth.title.range_not_satisfiable`
pub(crate) const fn title_range_not_satisfiable() -> Sentence<'static> {
    Sentence::plain("moth.title.range_not_satisfiable", "Range Not Satisfiable")
}

/// The name of the HTTP status 417, as the title of an answer. A browser shows it in English.
///
/// `moth.title.expectation_failed`
pub(crate) const fn title_expectation_failed() -> Sentence<'static> {
    Sentence::plain("moth.title.expectation_failed", "Expectation Failed")
}

/// The name of the HTTP status 421, as the title of an answer. A browser shows it in English.
///
/// `moth.title.misdirected_request`
pub(crate) const fn title_misdirected_request() -> Sentence<'static> {
    Sentence::plain("moth.title.misdirected_request", "Misdirected Request")
}

/// The name of the HTTP status 422, as the title of an answer. A browser shows it in English.
///
/// `moth.title.unprocessable_entity`
pub(crate) const fn title_unprocessable_entity() -> Sentence<'static> {
    Sentence::plain("moth.title.unprocessable_entity", "Unprocessable Entity")
}

/// The name of the HTTP status 425, as the title of an answer. A browser shows it in English.
///
/// `moth.title.too_early`
pub(crate) const fn title_too_early() -> Sentence<'static> {
    Sentence::plain("moth.title.too_early", "Too Early")
}

/// The name of the HTTP status 426, as the title of an answer. A browser shows it in English.
///
/// `moth.title.upgrade_required`
pub(crate) const fn title_upgrade_required() -> Sentence<'static> {
    Sentence::plain("moth.title.upgrade_required", "Upgrade Required")
}

/// The name of the HTTP status 428, as the title of an answer. A browser shows it in English.
///
/// `moth.title.precondition_required`
pub(crate) const fn title_precondition_required() -> Sentence<'static> {
    Sentence::plain("moth.title.precondition_required", "Precondition Required")
}

/// The name of the HTTP status 429, as the title of an answer. A browser shows it in English.
///
/// `moth.title.too_many_requests`
pub(crate) const fn title_too_many_requests() -> Sentence<'static> {
    Sentence::plain("moth.title.too_many_requests", "Too Many Requests")
}

/// The name of the HTTP status 431, as the title of an answer. A browser shows it in English.
///
/// `moth.title.request_header_fields_too_large`
pub(crate) const fn title_request_header_fields_too_large() -> Sentence<'static> {
    Sentence::plain("moth.title.request_header_fields_too_large", "Request Header Fields Too Large")
}

/// The name of the HTTP status 451, as the title of an answer. A browser shows it in English.
///
/// `moth.title.unavailable_for_legal_reasons`
pub(crate) const fn title_unavailable_for_legal_reasons() -> Sentence<'static> {
    Sentence::plain("moth.title.unavailable_for_legal_reasons", "Unavailable For Legal Reasons")
}

/// The name of the HTTP status 500, as the title of an answer. A browser shows it in English.
///
/// `moth.title.internal_server_error`
pub(crate) const fn title_internal_server_error() -> Sentence<'static> {
    Sentence::plain("moth.title.internal_server_error", "Internal Server Error")
}

/// The name of the HTTP status 501, as the title of an answer. A browser shows it in English.
///
/// `moth.title.not_implemented`
pub(crate) const fn title_not_implemented() -> Sentence<'static> {
    Sentence::plain("moth.title.not_implemented", "Not Implemented")
}

/// The name of the HTTP status 502, as the title of an answer. A browser shows it in English.
///
/// `moth.title.bad_gateway`
pub(crate) const fn title_bad_gateway() -> Sentence<'static> {
    Sentence::plain("moth.title.bad_gateway", "Bad Gateway")
}

/// The name of the HTTP status 503, as the title of an answer. A browser shows it in English.
///
/// `moth.title.service_unavailable`
pub(crate) const fn title_service_unavailable() -> Sentence<'static> {
    Sentence::plain("moth.title.service_unavailable", "Service Unavailable")
}

/// The name of the HTTP status 504, as the title of an answer. A browser shows it in English.
///
/// `moth.title.gateway_timeout`
pub(crate) const fn title_gateway_timeout() -> Sentence<'static> {
    Sentence::plain("moth.title.gateway_timeout", "Gateway Timeout")
}
