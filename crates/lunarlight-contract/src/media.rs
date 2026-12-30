//! The media types a contract writes and reads, each named once: the
//! document, each reader of one and each client say the same of them.

/// The media type of a body and an answer read as a type.
pub(crate) const JSON: &str = "application/json";

/// The media type of a stream of server-sent events.
pub(crate) const EVENTS: &str = "text/event-stream";

/// The media type of a file of any content type: the bytes of anything.
pub(crate) const FILE: &str = "application/octet-stream";

/// The range of every media type, which a file of any content type is
/// asked for as.
pub(crate) const EVERY: &str = "*/*";

/// The media type of an error's answer, an RFC 9457 problem.
pub(crate) const PROBLEM: &str = "application/problem+json";

/// The extension of a file's media type that says a client streams it.
pub(crate) const STREAMED: &str = "x-streamed";

/// Whether `media`, in lower case and without its parameters, is JSON:
/// `application/json`, or a media type of the structured suffix `+json`
/// that RFC 6839 gives each format written as JSON,
/// `application/vnd.api+json` or `application/hal+json`.
pub(crate) fn is_json(media: &str) -> bool {
    media == JSON || media.ends_with("+json")
}
