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
