//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-catalog`, and never by hand: a test fails
//! where the two differ.

#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// A route is a path the application answers.
#[cfg(feature = "problem")]
pub(crate) const fn explained_not_found_what() -> Sentence<'static> {
    Sentence::plain("moth.explained.not_found.what", "Nothing is found at the request's path.")
}

/// A route is a path the application answers.
#[cfg(feature = "problem")]
pub(crate) const fn explained_not_found_todo() -> Sentence<'static> {
    Sentence::plain("moth.explained.not_found.todo", "Check the path against the routes the application answers.")
}

/// Allow is the name of a header, and stays as it is.
#[cfg(feature = "problem")]
pub(crate) const fn explained_method_not_allowed_what() -> Sentence<'static> {
    Sentence::plain("moth.explained.method_not_allowed.what", "The request's method is not answered at its path.")
}

/// Allow is the name of a header, and stays as it is.
#[cfg(feature = "problem")]
pub(crate) const fn explained_method_not_allowed_todo() -> Sentence<'static> {
    Sentence::plain("moth.explained.method_not_allowed.todo", "Send it with one of the methods the answer's Allow names.")
}

/// The request is one a browser or a program sent to a web application.
#[cfg(feature = "problem")]
pub(crate) const fn explained_parameter_what() -> Sentence<'static> {
    Sentence::plain("moth.explained.parameter.what", "A value in the request's path does not decode to text, or holds a control character.")
}

/// The request is one a browser or a program sent to a web application.
#[cfg(feature = "problem")]
pub(crate) const fn explained_parameter_todo() -> Sentence<'static> {
    Sentence::plain("moth.explained.parameter.todo", "Write each value of the path in UTF-8, with each `%` the start of an escape, and no control character.")
}

/// The query is what follows the question mark in an address.
#[cfg(feature = "problem")]
pub(crate) const fn explained_query_what() -> Sentence<'static> {
    Sentence::plain("moth.explained.query.what", "The request's query cannot be read as a form.")
}

/// The query is what follows the question mark in an address.
#[cfg(feature = "problem")]
pub(crate) const fn explained_query_todo() -> Sentence<'static> {
    Sentence::plain("moth.explained.query.todo", "Write the query as a form writes one: each name and value in UTF-8, with each `%` the start of an escape, and no more fields than the application reads.")
}

/// The query is what follows the question mark in an address; the detail is the technical detail beside this text.
#[cfg(feature = "problem")]
pub(crate) const fn explained_missing_what() -> Sentence<'static> {
    Sentence::plain("moth.explained.missing.what", "The request's query lacks a value the application needs.")
}

/// The query is what follows the question mark in an address; the detail is the technical detail beside this text.
#[cfg(feature = "problem")]
pub(crate) const fn explained_missing_todo() -> Sentence<'static> {
    Sentence::plain("moth.explained.missing.todo", "Send the query with the value the detail names.")
}

/// The query is what follows the question mark in an address; the detail is the technical detail beside this text.
#[cfg(feature = "problem")]
pub(crate) const fn explained_repeated_what() -> Sentence<'static> {
    Sentence::plain("moth.explained.repeated.what", "The request's query gives a value more than once where the application reads one.")
}

/// The query is what follows the question mark in an address; the detail is the technical detail beside this text.
#[cfg(feature = "problem")]
pub(crate) const fn explained_repeated_todo() -> Sentence<'static> {
    Sentence::plain("moth.explained.repeated.todo", "Send the name the detail names once.")
}

/// The detail is the technical detail beside this text.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unreadable_what() -> Sentence<'static> {
    Sentence::plain("moth.explained.unreadable.what", "A value of the request is not one the application reads.")
}

/// The detail is the technical detail beside this text.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unreadable_todo() -> Sentence<'static> {
    Sentence::plain("moth.explained.unreadable.todo", "Send the value the detail names in the form the application reads it in.")
}

/// The body is the content of the request.
#[cfg(feature = "problem")]
pub(crate) const fn explained_text_what() -> Sentence<'static> {
    Sentence::plain("moth.explained.text.what", "The request's body is not text.")
}

/// The body is the content of the request.
#[cfg(feature = "problem")]
pub(crate) const fn explained_text_todo() -> Sentence<'static> {
    Sentence::plain("moth.explained.text.todo", "Send the body as UTF-8 text.")
}

/// Content-Type is the name of a header, and stays as it is; the detail is the technical detail beside this text.
#[cfg(feature = "problem")]
pub(crate) const fn explained_media_what() -> Sentence<'static> {
    Sentence::plain("moth.explained.media.what", "The request's body is not said to be of the type the application reads.")
}

/// Content-Type is the name of a header, and stays as it is; the detail is the technical detail beside this text.
#[cfg(feature = "problem")]
pub(crate) const fn explained_media_todo() -> Sentence<'static> {
    Sentence::plain("moth.explained.media.todo", "Send the body with the one Content-Type the detail names.")
}

/// The body is the content of the request; the detail is the technical detail beside this text.
#[cfg(feature = "problem")]
pub(crate) const fn explained_json_what() -> Sentence<'static> {
    Sentence::plain("moth.explained.json.what", "The request's body is not JSON the application reads.")
}

/// The body is the content of the request; the detail is the technical detail beside this text.
#[cfg(feature = "problem")]
pub(crate) const fn explained_json_todo() -> Sentence<'static> {
    Sentence::plain("moth.explained.json.todo", "Send the body as one JSON document, each member of an object named once, within the bounds the detail names.")
}

/// The detail is the technical detail beside this text.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unfit_what() -> Sentence<'static> {
    Sentence::plain("moth.explained.unfit.what", "The request's JSON is not the document the application reads.")
}

/// The detail is the technical detail beside this text.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unfit_todo() -> Sentence<'static> {
    Sentence::plain("moth.explained.unfit.todo", "Send the document the route reads: the detail says where the one sent first differs from it.")
}

/// The body is the content of the request.
#[cfg(feature = "problem")]
pub(crate) const fn explained_late_what() -> Sentence<'static> {
    Sentence::plain("moth.explained.late.what", "The request's body did not arrive in time.")
}

/// The body is the content of the request.
#[cfg(feature = "problem")]
pub(crate) const fn explained_late_todo() -> Sentence<'static> {
    Sentence::plain("moth.explained.late.todo", "Send the request again, over a connection that carries its body sooner, or with a shorter body.")
}

/// The body is the content of the request.
#[cfg(feature = "problem")]
pub(crate) const fn explained_broken_what() -> Sentence<'static> {
    Sentence::plain("moth.explained.broken.what", "The request's body broke off before its end.")
}

/// The body is the content of the request.
#[cfg(feature = "problem")]
pub(crate) const fn explained_broken_todo() -> Sentence<'static> {
    Sentence::plain("moth.explained.broken.todo", "Send the request again, with its whole body.")
}

/// The body is the content of the request; the detail is the technical detail beside this text.
#[cfg(feature = "problem")]
pub(crate) const fn explained_too_large_what() -> Sentence<'static> {
    Sentence::plain("moth.explained.too_large.what", "The request's body is longer than the application reads.")
}

/// The body is the content of the request; the detail is the technical detail beside this text.
#[cfg(feature = "problem")]
pub(crate) const fn explained_too_large_todo() -> Sentence<'static> {
    Sentence::plain("moth.explained.too_large.todo", "Send a shorter body: the detail says how long one may be.")
}

/// A handler is a part of the application that answers a request.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unwritten_what() -> Sentence<'static> {
    Sentence::plain("moth.explained.unwritten.what", "The application's answer could not be written.")
}

/// A handler is a part of the application that answers a request.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unwritten_todo() -> Sentence<'static> {
    Sentence::plain("moth.explained.unwritten.todo", "Report it to whoever runs the application: a handler answered with a value that cannot be written as JSON.")
}

/// A handler is a part of the application that answers a request, and an extractor what hands it a value.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unwired_what() -> Sentence<'static> {
    Sentence::plain("moth.explained.unwired.what", "The application asked for what nothing in it gives.")
}

/// A handler is a part of the application that answers a request, and an extractor what hands it a value.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unwired_todo() -> Sentence<'static> {
    Sentence::plain("moth.explained.unwired.todo", "Report it to whoever runs the application: a handler takes what its extractor does not say it needs, or the application was not started.")
}

/// The names with capitals are of headers, and stay as they are.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unupgraded_what() -> Sentence<'static> {
    Sentence::plain("moth.explained.unupgraded.what", "The request asks for no WebSocket the route speaks.")
}

/// The names with capitals are of headers, and stay as they are.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unupgraded_todo() -> Sentence<'static> {
    Sentence::plain("moth.explained.unupgraded.todo", "Open it as a WebSocket of version 13, as the answer's Upgrade and Sec-WebSocket-Version say.")
}

/// The names with capitals are of headers, and stay as they are.
#[cfg(feature = "problem")]
pub(crate) const fn explained_handshake_what() -> Sentence<'static> {
    Sentence::plain("moth.explained.handshake.what", "The request's WebSocket handshake is not one RFC 6455 writes.")
}

/// The names with capitals are of headers, and stay as they are.
#[cfg(feature = "problem")]
pub(crate) const fn explained_handshake_todo() -> Sentence<'static> {
    Sentence::plain("moth.explained.handshake.todo", "Open it with a Connection that names the upgrade and one Sec-WebSocket-Key of sixteen random bytes in base64, as a WebSocket client does.")
}

/// A host is the name in an address.
#[cfg(feature = "problem")]
pub(crate) const fn explained_misdirected_what() -> Sentence<'static> {
    Sentence::plain("moth.explained.misdirected.what", "The request was sent to a host the application does not answer as.")
}

/// A host is the name in an address.
#[cfg(feature = "problem")]
pub(crate) const fn explained_misdirected_todo() -> Sentence<'static> {
    Sentence::plain("moth.explained.misdirected.todo", "Send it to the application at one of its own names.")
}

/// An origin is the scheme, the host and the port of a site together.
#[cfg(feature = "problem")]
pub(crate) const fn explained_cross_origin_what() -> Sentence<'static> {
    Sentence::plain("moth.explained.cross_origin.what", "The request was sent from a page of another origin.")
}

/// An origin is the scheme, the host and the port of a site together.
#[cfg(feature = "problem")]
pub(crate) const fn explained_cross_origin_todo() -> Sentence<'static> {
    Sentence::plain("moth.explained.cross_origin.todo", "Send it from the application's own pages, or from an origin it lets in.")
}

/// An origin is the scheme, the host and the port of a site together.
#[cfg(feature = "problem")]
pub(crate) const fn explained_preflight_what() -> Sentence<'static> {
    Sentence::plain("moth.explained.preflight.what", "A browser asked to send a request the application does not let in.")
}

/// An origin is the scheme, the host and the port of a site together.
#[cfg(feature = "problem")]
pub(crate) const fn explained_preflight_todo() -> Sentence<'static> {
    Sentence::plain("moth.explained.preflight.todo", "Send it from an origin, with a method and headers, the application lets in.")
}

/// Retry-After is the name of a header, and stays as it is; the limit is how many requests are let through in a time.
#[cfg(all(feature = "problem", feature = "limit"))]
pub(crate) const fn explained_rate_limited_what() -> Sentence<'static> {
    Sentence::plain("moth.explained.rate_limited.what", "The request is past a rate limit of the application's.")
}

/// Retry-After is the name of a header, and stays as it is; the limit is how many requests are let through in a time.
#[cfg(all(feature = "problem", feature = "limit"))]
pub(crate) const fn explained_rate_limited_todo() -> Sentence<'static> {
    Sentence::plain("moth.explained.rate_limited.todo", "Send it again later, once the wait the answer's Retry-After names, where it names one, has passed.")
}

/// A rate limit is how many requests are let through in a time.
#[cfg(all(feature = "problem", feature = "limit"))]
pub(crate) const fn explained_limit_unkept_what() -> Sentence<'static> {
    Sentence::plain("moth.explained.limit_unkept.what", "The application could not count the request against its rate limits.")
}

/// A rate limit is how many requests are let through in a time.
#[cfg(all(feature = "problem", feature = "limit"))]
pub(crate) const fn explained_limit_unkept_todo() -> Sentence<'static> {
    Sentence::plain("moth.explained.limit_unkept.todo", "Send it again later; if it goes on, have whoever runs the application check the store of its rate limits.")
}

/// The value is one a request names, such as a file's name. A path is the place of a file or the name of a key.
#[cfg(feature = "problem")]
pub(crate) const fn explained_segment_what() -> Sentence<'static> {
    Sentence::plain("moth.explained.segment.what", "A value cannot stand in a path as one name.")
}

/// The value is one a request names, such as a file's name.
#[cfg(feature = "problem")]
pub(crate) const fn explained_segment_means() -> Sentence<'static> {
    Sentence::plain("moth.explained.segment.means", "Nothing was looked up or written by it.")
}

/// It is how a name is written that can stand in a path.
#[cfg(feature = "problem")]
pub(crate) const fn explained_segment_todo() -> Sentence<'static> {
    Sentence::plain("moth.explained.segment.todo", "Give a name that is not empty, holds no slash, no backslash and no control character, and is more than dots.")
}
