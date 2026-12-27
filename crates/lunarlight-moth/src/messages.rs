//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::{Sentence, Whole};

/// What the request asked for did not happen.
///
/// `moth.undone`
pub(crate) const fn undone() -> Sentence<'static> {
    Sentence::plain("moth.undone", "The request was not acted on.")
}

/// What the request asked for did not happen, and sending it again changes nothing.
///
/// `moth.faulted`
pub(crate) const fn faulted() -> Sentence<'static> {
    Sentence::plain("moth.faulted", "The request was not acted on: the fault is the application's.")
}

/// What the request asked for did not happen.
///
/// `moth.nothing_done`
#[cfg(feature = "idempotency")]
pub(crate) const fn nothing_done() -> Sentence<'static> {
    Sentence::plain("moth.nothing_done", "Nothing was done.")
}

/// It is a request that was sent again.
///
/// `moth.not_twice`
#[cfg(feature = "idempotency")]
pub(crate) const fn not_twice() -> Sentence<'static> {
    Sentence::plain("moth.not_twice", "It is not carried out a second time.")
}

/// A route is a path the application answers.
///
/// `moth.refused.not_found`
pub(crate) const fn refused_not_found() -> Sentence<'static> {
    Sentence::plain("moth.refused.not_found", "no route answers the request's path")
}

/// The methods are names of HTTP, such as 'GET, HEAD', and stay as they are.
///
/// `moth.refused.method_not_allowed`
pub(crate) fn refused_method_not_allowed(methods: &str) -> Sentence<'_> {
    let english = format!("no route answers the request's method at its path, which answers {methods}");
    Sentence::new("moth.refused.method_not_allowed", english)
        .public("methods", methods)
}

/// The name is of a part of the path, as the application names it.
///
/// `moth.refused.parameter`
pub(crate) fn refused_parameter(name: &str) -> Sentence<'_> {
    let english = format!("the path's value of `{name}` does not decode to text");
    Sentence::new("moth.refused.parameter", english)
        .public("name", name)
}

/// The query is what follows the question mark in an address.
///
/// `moth.refused.query`
pub(crate) const fn refused_query() -> Sentence<'static> {
    Sentence::plain("moth.refused.query", "the query is not a form whose names and values decode to text, of as many fields as are read")
}

/// The query is what follows the question mark in an address, and the name is of a field of it.
///
/// `moth.refused.missing`
pub(crate) fn refused_missing(name: &str) -> Sentence<'_> {
    let english = format!("the query has no value of `{name}`");
    Sentence::new("moth.refused.missing", english)
        .public("name", name)
}

/// The query is what follows the question mark in an address, and the name is of a field of it.
///
/// `moth.refused.repeated`
pub(crate) fn refused_repeated(name: &str) -> Sentence<'_> {
    let english = format!("the query gives `{name}` more than once, and the handler reads one value of it");
    Sentence::new("moth.refused.repeated", english)
        .public("name", name)
}

/// The name is of a value in the request; the handler is the part of the application that answers it.
///
/// `moth.refused.unreadable`
pub(crate) fn refused_unreadable(name: &str) -> Sentence<'_> {
    let english = format!("the value of `{name}` is not one the handler reads");
    Sentence::new("moth.refused.unreadable", english)
        .public("name", name)
}

/// The body is the content of the request.
///
/// `moth.refused.text`
pub(crate) const fn refused_text() -> Sentence<'static> {
    Sentence::plain("moth.refused.text", "the body is not UTF-8 text")
}

/// What is expected is the name of a type of content, such as 'application/json'.
///
/// `moth.refused.media`
pub(crate) fn refused_media(expected: &str) -> Sentence<'_> {
    let english = format!("the body is not said to be `{expected}`, which the handler reads it as");
    Sentence::new("moth.refused.media", english)
        .public("expected", expected)
}

/// The fault says why, as a part of a sentence in English.
///
/// `moth.refused.json`
pub(crate) fn refused_json(fault: &str) -> Sentence<'_> {
    let english = format!("the body is not JSON the application reads: {fault}");
    Sentence::new("moth.refused.json", english)
        .public("fault", fault)
}

/// The body is the content of the request, and the line and the column are where it first differs.
///
/// `moth.refused.unfit`
pub(crate) fn refused_unfit(line: impl Into<Whole>, column: impl Into<Whole>) -> Sentence<'static> {
    let line: Whole = line.into();
    let column: Whole = column.into();
    let english = format!("the body's JSON is not the document the handler reads, at line {line}, column {column}");
    Sentence::new("moth.refused.unfit", english)
        .public("line", line)
        .public("column", column)
}

/// The body is the content of the request.
///
/// `moth.refused.too_large`
pub(crate) fn refused_too_large(most: impl Into<Whole>) -> Sentence<'static> {
    let most: Whole = most.into();
    let english = format!("the body is longer than the {most} bytes the application reads");
    Sentence::new("moth.refused.too_large", english)
        .public("most", most)
}

/// The body is the content of the request; the host is what runs the application.
///
/// `moth.refused.late`
pub(crate) const fn refused_late() -> Sentence<'static> {
    Sentence::plain("moth.refused.late", "the body did not arrive in the time its host waits for one")
}

/// The body is the content of the request.
///
/// `moth.refused.broken`
pub(crate) const fn refused_broken() -> Sentence<'static> {
    Sentence::plain("moth.refused.broken", "the body broke off before it was read whole")
}

/// The handler is the part of the application that answers the request.
///
/// `moth.refused.unwritten`
pub(crate) const fn refused_unwritten() -> Sentence<'static> {
    Sentence::plain("moth.refused.unwritten", "the handler's answer cannot be written as JSON")
}

/// A webhook is where another service delivers its events, each signed.
///
/// `moth.refused.unverified`
#[cfg(feature = "webhook")]
pub(crate) const fn refused_unverified() -> Sentence<'static> {
    Sentence::plain("moth.refused.unverified", "the request is not a delivery the route's webhook verifies")
}

/// What it needs is said as a part of a sentence in English, for whoever writes the application.
///
/// `moth.refused.unwired`
pub(crate) fn refused_unwired(need: &str) -> Sentence<'_> {
    let english = format!("the handler was not given what it takes: {need}");
    Sentence::new("moth.refused.unwired", english)
        .public("need", need)
}

/// WebSocket is the name of a protocol, and 13 its version.
///
/// `moth.refused.unupgraded`
pub(crate) const fn refused_unupgraded() -> Sentence<'static> {
    Sentence::plain("moth.refused.unupgraded", "the request asks for no WebSocket of the version the route speaks, 13")
}

/// The names with capitals are of headers, and stay as they are.
///
/// `moth.refused.handshake`
pub(crate) const fn refused_handshake() -> Sentence<'static> {
    Sentence::plain("moth.refused.handshake", "the request's WebSocket handshake lacks a Connection that names the upgrade or one Sec-WebSocket-Key of sixteen bytes")
}

/// Host is the name of a header, and stays as it is.
///
/// `moth.refused.misdirected`
pub(crate) const fn refused_misdirected() -> Sentence<'static> {
    Sentence::plain("moth.refused.misdirected", "the request's Host names no host the application answers as")
}

/// Origin is the name of a header, and stays as it is.
///
/// `moth.refused.cross_origin`
pub(crate) const fn refused_cross_origin() -> Sentence<'static> {
    Sentence::plain("moth.refused.cross_origin", "the request's Origin is neither the application's own nor one it lets in")
}

/// A preflight is a question a browser sends before the request itself.
///
/// `moth.refused.preflight`
pub(crate) const fn refused_preflight() -> Sentence<'static> {
    Sentence::plain("moth.refused.preflight", "the request's preflight asks for what the application does not let in")
}

/// The limit is how many requests are let through in a time, by the name the application gave it.
///
/// `moth.refused.rate_limited.named`
#[cfg(feature = "limit")]
pub(crate) fn refused_rate_limited_named(limit: &str) -> Sentence<'_> {
    let english = format!("the request is past the rate limit `{limit}`");
    Sentence::new("moth.refused.rate_limited.named", english)
        .public("limit", limit)
}

/// A rate limit is how many requests are let through in a time.
///
/// `moth.refused.rate_limited.lost`
#[cfg(feature = "limit")]
pub(crate) const fn refused_rate_limited_lost() -> Sentence<'static> {
    Sentence::plain("moth.refused.rate_limited.lost", "the request came with so many others at once that the rate limits could not count it")
}

/// A rate limit is how many requests are let through in a time.
///
/// `moth.refused.limit_unkept`
#[cfg(feature = "limit")]
pub(crate) const fn refused_limit_unkept() -> Sentence<'static> {
    Sentence::plain("moth.refused.limit_unkept", "a rate limit that holds the request could not be kept")
}

/// The request is one a browser or a program sent to a web application.
///
/// `moth.feature.other.what`
pub(crate) const fn feature_other_what() -> Sentence<'static> {
    Sentence::plain("moth.feature.other.what", "The request was refused.")
}

/// The request is one a browser or a program sent to a web application.
///
/// `moth.feature.other.todo`
pub(crate) const fn feature_other_todo() -> Sentence<'static> {
    Sentence::plain("moth.feature.other.todo", "Send the request as the application reads it.")
}

/// The file is what the application answers with.
///
/// `moth.feature.file.media`
pub(crate) const fn feature_file_media() -> Sentence<'static> {
    Sentence::plain("moth.feature.file.media", "what a file is said to be is no media type")
}

/// The file is what the application answers with.
///
/// `moth.feature.file.name`
pub(crate) const fn feature_file_name() -> Sentence<'static> {
    Sentence::plain("moth.feature.file.name", "a file's name is not one segment of a path")
}

/// An entity tag names a version of the file.
///
/// `moth.feature.file.tag`
pub(crate) const fn feature_file_tag() -> Sentence<'static> {
    Sentence::plain("moth.feature.file.tag", "a file's entity tag is not written as one")
}

/// The file is what the application answers with.
///
/// `moth.feature.file.modified`
pub(crate) const fn feature_file_modified() -> Sentence<'static> {
    Sentence::plain("moth.feature.file.modified", "a file was last changed at a time no HTTP date writes")
}

/// The file is what the application answers with.
///
/// `moth.feature.file.too_large`
pub(crate) const fn feature_file_too_large() -> Sentence<'static> {
    Sentence::plain("moth.feature.file.too_large", "a file is longer than the application lets an answer be")
}

/// The file is what the application answers with.
///
/// `moth.feature.file.what`
pub(crate) const fn feature_file_what() -> Sentence<'static> {
    Sentence::plain("moth.feature.file.what", "The application could not answer with a file.")
}

/// The file is what the application answers with.
///
/// `moth.feature.file.todo`
pub(crate) const fn feature_file_todo() -> Sentence<'static> {
    Sentence::plain("moth.feature.file.todo", "Report it to whoever runs the application: a file is answered with a type, a name, a tag or a time that is none, or is longer than its answers may be.")
}

/// The form is the content of the request, as a page in a browser sends one.
///
/// `moth.feature.form.undecoded`
pub(crate) const fn feature_form_undecoded() -> Sentence<'static> {
    Sentence::plain("moth.feature.form.undecoded", "the body is not a form whose names and values decode to text")
}

/// The fault says why, as a part of a sentence in English.
///
/// `moth.feature.form.unread`
pub(crate) fn feature_form_unread(fault: &str) -> Sentence<'_> {
    let english = format!("the body is not a form the application reads: {fault}");
    Sentence::new("moth.feature.form.unread", english)
        .public("fault", fault)
}

/// The form is the content of the request, as a page in a browser sends one.
///
/// `moth.feature.form.unfit`
pub(crate) const fn feature_form_unfit() -> Sentence<'static> {
    Sentence::plain("moth.feature.form.unfit", "the form's fields are not the ones the handler reads")
}

/// The field is named as the application names it.
///
/// `moth.feature.form.unfit_at`
pub(crate) fn feature_form_unfit_at(field: &str) -> Sentence<'_> {
    let english = format!("the form's fields are not the ones the handler reads, at `{field}`");
    Sentence::new("moth.feature.form.unfit_at", english)
        .public("field", field)
}

/// The form is the content of the request, as a page in a browser sends one.
///
/// `moth.feature.form.what`
pub(crate) const fn feature_form_what() -> Sentence<'static> {
    Sentence::plain("moth.feature.form.what", "The request's body is not a form the application reads.")
}

/// The form is the content of the request, as a page in a browser sends one.
///
/// `moth.feature.form.todo`
pub(crate) const fn feature_form_todo() -> Sentence<'static> {
    Sentence::plain("moth.feature.form.todo", "Send the body as a form writes one: each name and value in UTF-8, with each `%` the start of an escape, within the bounds the detail names.")
}

/// The form is the content of the request, as a page in a browser sends one.
///
/// `moth.feature.form_unfit.what`
pub(crate) const fn feature_form_unfit_what() -> Sentence<'static> {
    Sentence::plain("moth.feature.form_unfit.what", "The request's form does not have the fields the application reads.")
}

/// The form is the content of the request, as a page in a browser sends one.
///
/// `moth.feature.form_unfit.todo`
pub(crate) const fn feature_form_unfit_todo() -> Sentence<'static> {
    Sentence::plain("moth.feature.form_unfit.todo", "Send the fields the route reads, each once and of its kind: the detail names the first that differs where it can.")
}

/// Content-Type is the name of a header and boundary of a part of it, and stay as they are.
///
/// `moth.feature.multipart.unbounded`
pub(crate) const fn feature_multipart_unbounded() -> Sentence<'static> {
    Sentence::plain("moth.feature.multipart.unbounded", "the request's Content-Type names no one boundary of a form in parts")
}

/// The fault says why, as a part of a sentence in English.
///
/// `moth.feature.multipart.unread`
pub(crate) fn feature_multipart_unread(fault: &str) -> Sentence<'_> {
    let english = format!("the body is not a form in parts the application reads: {fault}");
    Sentence::new("moth.feature.multipart.unread", english)
        .public("fault", fault)
}

/// A form in parts is one that may hold files.
///
/// `moth.feature.multipart.what`
pub(crate) const fn feature_multipart_what() -> Sentence<'static> {
    Sentence::plain("moth.feature.multipart.what", "The request's body is not a form in parts the application reads.")
}

/// A form in parts is one that may hold files.
///
/// `moth.feature.multipart.todo`
pub(crate) const fn feature_multipart_todo() -> Sentence<'static> {
    Sentence::plain("moth.feature.multipart.todo", "Send the body as RFC 7578 writes multipart/form-data, its boundary named once in the Content-Type, within the bounds the detail names.")
}

/// A nonce is a random number that is used once.
///
/// `moth.feature.nonce.detail`
pub(crate) const fn feature_nonce_detail() -> Sentence<'static> {
    Sentence::plain("moth.feature.nonce.detail", "the page needs a nonce, and the source of random bytes could not give one")
}

/// A nonce is a random number that is used once.
///
/// `moth.feature.nonce.what`
pub(crate) const fn feature_nonce_what() -> Sentence<'static> {
    Sentence::plain("moth.feature.nonce.what", "The page could not be written.")
}

/// A nonce is a random number that is used once.
///
/// `moth.feature.nonce.means`
pub(crate) const fn feature_nonce_means() -> Sentence<'static> {
    Sentence::plain("moth.feature.nonce.means", "The server could not draw the random number that marks the page's own scripts.")
}

/// A nonce is a random number that is used once.
///
/// `moth.feature.nonce.todo`
pub(crate) const fn feature_nonce_todo() -> Sentence<'static> {
    Sentence::plain("moth.feature.nonce.todo", "Ask for the page again; if it goes on, the application needs mending.")
}

/// The application broke as it worked, through a fault of its own.
///
/// `moth.feature.panicked.detail`
pub(crate) const fn feature_panicked_detail() -> Sentence<'static> {
    Sentence::plain("moth.feature.panicked.detail", "the application panicked as it answered")
}

/// The application broke as it worked, through a fault of its own.
///
/// `moth.feature.panicked.what`
pub(crate) const fn feature_panicked_what() -> Sentence<'static> {
    Sentence::plain("moth.feature.panicked.what", "The server failed as it answered the request.")
}

/// The application broke as it worked, through a fault of its own.
///
/// `moth.feature.panicked.means`
pub(crate) const fn feature_panicked_means() -> Sentence<'static> {
    Sentence::plain("moth.feature.panicked.means", "The request may have been acted on in part.")
}

/// The application broke as it worked, through a fault of its own.
///
/// `moth.feature.panicked.todo`
pub(crate) const fn feature_panicked_todo() -> Sentence<'static> {
    Sentence::plain("moth.feature.panicked.todo", "Look at what it asked for before it is sent again; if it goes on, the application needs mending.")
}

/// A redirect sends a browser on to another address.
///
/// `moth.feature.redirect.character`
pub(crate) fn feature_redirect_character(at: impl Into<Whole>) -> Sentence<'static> {
    let at: Whole = at.into();
    let english = format!("a redirect's place holds a character a URL does not write as it is, at byte {at}");
    Sentence::new("moth.feature.redirect.character", english)
        .public("at", at)
}

/// A redirect sends a browser on to another address.
///
/// `moth.feature.redirect.relative`
pub(crate) const fn feature_redirect_relative() -> Sentence<'static> {
    Sentence::plain("moth.feature.redirect.relative", "a redirect's path does not start with a `/`")
}

/// A redirect sends a browser on to another address.
///
/// `moth.feature.redirect.authority`
pub(crate) const fn feature_redirect_authority() -> Sentence<'static> {
    Sentence::plain("moth.feature.redirect.authority", "a redirect's path starts with `//`, which is read as a host")
}

/// A redirect sends a browser on to another address.
///
/// `moth.feature.redirect.login`
pub(crate) const fn feature_redirect_login() -> Sentence<'static> {
    Sentence::plain("moth.feature.redirect.login", "a redirect's URL carries a login")
}

/// A redirect sends a browser on to another address.
///
/// `moth.feature.redirect.url`
pub(crate) const fn feature_redirect_url() -> Sentence<'static> {
    Sentence::plain("moth.feature.redirect.url", "a redirect's URL is no http or https URL whose origin every reader finds")
}

/// A redirect sends a browser on to another address.
///
/// `moth.feature.redirect.unlisted`
pub(crate) const fn feature_redirect_unlisted() -> Sentence<'static> {
    Sentence::plain("moth.feature.redirect.unlisted", "a redirect's URL is at an origin the application does not list")
}

/// A redirect sends a browser on to another address.
///
/// `moth.feature.redirect.origin`
pub(crate) const fn feature_redirect_origin() -> Sentence<'static> {
    Sentence::plain("moth.feature.redirect.origin", "an origin listed for redirects is no origin alone")
}

/// A redirect sends a browser on to another address.
///
/// `moth.feature.redirect.what`
pub(crate) const fn feature_redirect_what() -> Sentence<'static> {
    Sentence::plain("moth.feature.redirect.what", "The place the request asks to be sent on to is not one the application sends to.")
}

/// A redirect sends a browser on to another address.
///
/// `moth.feature.redirect.todo`
pub(crate) const fn feature_redirect_todo() -> Sentence<'static> {
    Sentence::plain("moth.feature.redirect.todo", "Ask for a path of the application's own, or a URL at an origin it lists.")
}

/// The request changes something only where nobody else changed it since it was read.
///
/// `moth.feature.precondition.detail`
#[cfg(feature = "caching")]
pub(crate) const fn feature_precondition_detail() -> Sentence<'static> {
    Sentence::plain("moth.feature.precondition.detail", "the request is for another version of what it names")
}

/// The request changes something only where nobody else changed it since it was read.
///
/// `moth.feature.precondition.what`
#[cfg(feature = "caching")]
pub(crate) const fn feature_precondition_what() -> Sentence<'static> {
    Sentence::plain("moth.feature.precondition.what", "The request is for another version.")
}

/// The request changes something only where nobody else changed it since it was read.
///
/// `moth.feature.precondition.means`
#[cfg(feature = "caching")]
pub(crate) const fn feature_precondition_means() -> Sentence<'static> {
    Sentence::plain("moth.feature.precondition.means", "Nothing was changed: what it names is not the version the request says.")
}

/// The request changes something only where nobody else changed it since it was read.
///
/// `moth.feature.precondition.todo`
#[cfg(feature = "caching")]
pub(crate) const fn feature_precondition_todo() -> Sentence<'static> {
    Sentence::plain("moth.feature.precondition.todo", "Read it again, and send the change for the version it is.")
}

/// The fault says what is wrong, in English. An answer may say how long it is kept.
///
/// `moth.feature.cache_control.detail`
#[cfg(feature = "caching")]
pub(crate) fn feature_cache_control_detail(fault: &str) -> Sentence<'_> {
    let english = String::from(fault);
    Sentence::new("moth.feature.cache_control.detail", english)
        .public("fault", fault)
}

/// The fault says what is wrong, in English. An answer may say how long it is kept.
///
/// `moth.feature.cache_control.what`
#[cfg(feature = "caching")]
pub(crate) const fn feature_cache_control_what() -> Sentence<'static> {
    Sentence::plain("moth.feature.cache_control.what", "The application could not say how its answer is kept.")
}

/// The fault says what is wrong, in English. An answer may say how long it is kept.
///
/// `moth.feature.cache_control.means`
#[cfg(feature = "caching")]
pub(crate) const fn feature_cache_control_means() -> Sentence<'static> {
    Sentence::plain("moth.feature.cache_control.means", "What was asked may have been done: the fault is in how it is answered.")
}

/// The fault says what is wrong, in English. An answer may say how long it is kept.
///
/// `moth.feature.cache_control.todo`
#[cfg(feature = "caching")]
pub(crate) const fn feature_cache_control_todo() -> Sentence<'static> {
    Sentence::plain("moth.feature.cache_control.todo", "Report it to whoever runs the application: two directives contradict, or one is said twice.")
}

/// A key is a text sent with a request so that the request is carried out once, however often it is sent. Idempotency-Key is the name of a header, and stays as it is.
///
/// `moth.feature.idempotency.missing.detail`
#[cfg(feature = "idempotency")]
pub(crate) const fn feature_idempotency_missing_detail() -> Sentence<'static> {
    Sentence::plain("moth.feature.idempotency.missing.detail", "the request has no idempotency key")
}

/// A key is a text sent with a request so that the request is carried out once, however often it is sent. Idempotency-Key is the name of a header, and stays as it is.
///
/// `moth.feature.idempotency.missing.what`
#[cfg(feature = "idempotency")]
pub(crate) const fn feature_idempotency_missing_what() -> Sentence<'static> {
    Sentence::plain("moth.feature.idempotency.missing.what", "The request has no Idempotency-Key.")
}

/// A key is a text sent with a request so that the request is carried out once, however often it is sent. Idempotency-Key is the name of a header, and stays as it is.
///
/// `moth.feature.idempotency.missing.means`
#[cfg(feature = "idempotency")]
pub(crate) const fn feature_idempotency_missing_means() -> Sentence<'static> {
    Sentence::plain("moth.feature.idempotency.missing.means", "Nothing was done: sent again, it could not be told from a second one.")
}

/// A key is a text sent with a request so that the request is carried out once, however often it is sent. Idempotency-Key is the name of a header, and stays as it is.
///
/// `moth.feature.idempotency.missing.todo`
#[cfg(feature = "idempotency")]
pub(crate) const fn feature_idempotency_missing_todo() -> Sentence<'static> {
    Sentence::plain("moth.feature.idempotency.missing.todo", "Send it with an Idempotency-Key of its own, such as a random UUID, and the same key each time it is sent again.")
}

/// A key is a text sent with a request so that the request is carried out once, however often it is sent. Idempotency-Key is the name of a header, and stays as it is.
///
/// `moth.feature.idempotency.unread.detail`
#[cfg(feature = "idempotency")]
pub(crate) const fn feature_idempotency_unread_detail() -> Sentence<'static> {
    Sentence::plain("moth.feature.idempotency.unread.detail", "the request's idempotency key cannot be read")
}

/// A key is a text sent with a request so that the request is carried out once, however often it is sent. Idempotency-Key is the name of a header, and stays as it is.
///
/// `moth.feature.idempotency.unread.what`
#[cfg(feature = "idempotency")]
pub(crate) const fn feature_idempotency_unread_what() -> Sentence<'static> {
    Sentence::plain("moth.feature.idempotency.unread.what", "The request's Idempotency-Key cannot be read.")
}

/// A key is a text sent with a request so that the request is carried out once, however often it is sent. Idempotency-Key is the name of a header, and stays as it is.
///
/// `moth.feature.idempotency.unread.todo`
#[cfg(feature = "idempotency")]
pub(crate) const fn feature_idempotency_unread_todo() -> Sentence<'static> {
    Sentence::plain("moth.feature.idempotency.unread.todo", "Send one key, of at most 255 printable ASCII characters.")
}

/// A key is a text sent with a request so that the request is carried out once, however often it is sent. Idempotency-Key is the name of a header, and stays as it is.
///
/// `moth.feature.idempotency.callerless.detail`
#[cfg(feature = "idempotency")]
pub(crate) const fn feature_idempotency_callerless_detail() -> Sentence<'static> {
    Sentence::plain("moth.feature.idempotency.callerless.detail", "nobody is known to have sent the request, so its key is nobody's")
}

/// A key is a text sent with a request so that the request is carried out once, however often it is sent. Idempotency-Key is the name of a header, and stays as it is.
///
/// `moth.feature.idempotency.callerless.what`
#[cfg(feature = "idempotency")]
pub(crate) const fn feature_idempotency_callerless_what() -> Sentence<'static> {
    Sentence::plain("moth.feature.idempotency.callerless.what", "Nobody is known to have sent the request.")
}

/// A key is a text sent with a request so that the request is carried out once, however often it is sent. Idempotency-Key is the name of a header, and stays as it is.
///
/// `moth.feature.idempotency.callerless.means`
#[cfg(feature = "idempotency")]
pub(crate) const fn feature_idempotency_callerless_means() -> Sentence<'static> {
    Sentence::plain("moth.feature.idempotency.callerless.means", "Nothing was done: an Idempotency-Key belongs to whoever sends it.")
}

/// A key is a text sent with a request so that the request is carried out once, however often it is sent. Idempotency-Key is the name of a header, and stays as it is.
///
/// `moth.feature.idempotency.callerless.todo`
#[cfg(feature = "idempotency")]
pub(crate) const fn feature_idempotency_callerless_todo() -> Sentence<'static> {
    Sentence::plain("moth.feature.idempotency.callerless.todo", "Sign in, and send it again.")
}

/// A key is a text sent with a request so that the request is carried out once, however often it is sent. Idempotency-Key is the name of a header, and stays as it is.
///
/// `moth.feature.idempotency.reused.detail`
#[cfg(feature = "idempotency")]
pub(crate) const fn feature_idempotency_reused_detail() -> Sentence<'static> {
    Sentence::plain("moth.feature.idempotency.reused.detail", "the idempotency key was used for another request")
}

/// A key is a text sent with a request so that the request is carried out once, however often it is sent. Idempotency-Key is the name of a header, and stays as it is.
///
/// `moth.feature.idempotency.reused.what`
#[cfg(feature = "idempotency")]
pub(crate) const fn feature_idempotency_reused_what() -> Sentence<'static> {
    Sentence::plain("moth.feature.idempotency.reused.what", "The Idempotency-Key was used for another request.")
}

/// A key is a text sent with a request so that the request is carried out once, however often it is sent. Idempotency-Key is the name of a header, and stays as it is.
///
/// `moth.feature.idempotency.reused.todo`
#[cfg(feature = "idempotency")]
pub(crate) const fn feature_idempotency_reused_todo() -> Sentence<'static> {
    Sentence::plain("moth.feature.idempotency.reused.todo", "Send this request with a key of its own.")
}

/// A key is a text sent with a request so that the request is carried out once, however often it is sent. Idempotency-Key is the name of a header, and stays as it is.
///
/// `moth.feature.idempotency.busy.detail`
#[cfg(feature = "idempotency")]
pub(crate) const fn feature_idempotency_busy_detail() -> Sentence<'static> {
    Sentence::plain("moth.feature.idempotency.busy.detail", "a request with this idempotency key is under way")
}

/// A key is a text sent with a request so that the request is carried out once, however often it is sent. Idempotency-Key is the name of a header, and stays as it is.
///
/// `moth.feature.idempotency.busy.what`
#[cfg(feature = "idempotency")]
pub(crate) const fn feature_idempotency_busy_what() -> Sentence<'static> {
    Sentence::plain("moth.feature.idempotency.busy.what", "A request with this Idempotency-Key is under way.")
}

/// A key is a text sent with a request so that the request is carried out once, however often it is sent. Idempotency-Key is the name of a header, and stays as it is.
///
/// `moth.feature.idempotency.busy.todo`
#[cfg(feature = "idempotency")]
pub(crate) const fn feature_idempotency_busy_todo() -> Sentence<'static> {
    Sentence::plain("moth.feature.idempotency.busy.todo", "Wait, and send the same request again to be given its answer.")
}

/// A key is a text sent with a request so that the request is carried out once, however often it is sent. Idempotency-Key is the name of a header, and stays as it is.
///
/// `moth.feature.idempotency.unsettled.detail`
#[cfg(feature = "idempotency")]
pub(crate) const fn feature_idempotency_unsettled_detail() -> Sentence<'static> {
    Sentence::plain("moth.feature.idempotency.unsettled.detail", "what became of the request with this idempotency key is not known")
}

/// A key is a text sent with a request so that the request is carried out once, however often it is sent. Idempotency-Key is the name of a header, and stays as it is.
///
/// `moth.feature.idempotency.unsettled.what`
#[cfg(feature = "idempotency")]
pub(crate) const fn feature_idempotency_unsettled_what() -> Sentence<'static> {
    Sentence::plain("moth.feature.idempotency.unsettled.what", "A request with this Idempotency-Key was begun, and what became of it is not known.")
}

/// A key is a text sent with a request so that the request is carried out once, however often it is sent. Idempotency-Key is the name of a header, and stays as it is.
///
/// `moth.feature.idempotency.unsettled.means`
#[cfg(feature = "idempotency")]
pub(crate) const fn feature_idempotency_unsettled_means() -> Sentence<'static> {
    Sentence::plain("moth.feature.idempotency.unsettled.means", "It is not carried out a second time, as it may have been done.")
}

/// A key is a text sent with a request so that the request is carried out once, however often it is sent. Idempotency-Key is the name of a header, and stays as it is.
///
/// `moth.feature.idempotency.unsettled.todo`
#[cfg(feature = "idempotency")]
pub(crate) const fn feature_idempotency_unsettled_todo() -> Sentence<'static> {
    Sentence::plain("moth.feature.idempotency.unsettled.todo", "Find out whether it was done, and send it with a new key only where it was not.")
}

/// A key is a text sent with a request so that the request is carried out once, however often it is sent. Idempotency-Key is the name of a header, and stays as it is.
///
/// `moth.feature.idempotency.unkept.detail`
#[cfg(feature = "idempotency")]
pub(crate) const fn feature_idempotency_unkept_detail() -> Sentence<'static> {
    Sentence::plain("moth.feature.idempotency.unkept.detail", "the answer to the request with this idempotency key was not kept")
}

/// A key is a text sent with a request so that the request is carried out once, however often it is sent. Idempotency-Key is the name of a header, and stays as it is.
///
/// `moth.feature.idempotency.unkept.what`
#[cfg(feature = "idempotency")]
pub(crate) const fn feature_idempotency_unkept_what() -> Sentence<'static> {
    Sentence::plain("moth.feature.idempotency.unkept.what", "A request with this Idempotency-Key was carried out, and its answer is not given again.")
}

/// A key is a text sent with a request so that the request is carried out once, however often it is sent. Idempotency-Key is the name of a header, and stays as it is.
///
/// `moth.feature.idempotency.unkept.todo`
#[cfg(feature = "idempotency")]
pub(crate) const fn feature_idempotency_unkept_todo() -> Sentence<'static> {
    Sentence::plain("moth.feature.idempotency.unkept.todo", "Read what it made from where it is kept.")
}

/// A key is a text sent with a request so that the request is carried out once, however often it is sent. Idempotency-Key is the name of a header, and stays as it is.
///
/// `moth.feature.idempotency.unavailable.detail`
#[cfg(feature = "idempotency")]
pub(crate) const fn feature_idempotency_unavailable_detail() -> Sentence<'static> {
    Sentence::plain("moth.feature.idempotency.unavailable.detail", "the idempotency key could not be looked up")
}

/// A key is a text sent with a request so that the request is carried out once, however often it is sent. Idempotency-Key is the name of a header, and stays as it is.
///
/// `moth.feature.idempotency.unavailable.what`
#[cfg(feature = "idempotency")]
pub(crate) const fn feature_idempotency_unavailable_what() -> Sentence<'static> {
    Sentence::plain("moth.feature.idempotency.unavailable.what", "Whether the Idempotency-Key was used could not be looked up.")
}

/// A key is a text sent with a request so that the request is carried out once, however often it is sent. Idempotency-Key is the name of a header, and stays as it is.
///
/// `moth.feature.idempotency.unavailable.todo`
#[cfg(feature = "idempotency")]
pub(crate) const fn feature_idempotency_unavailable_todo() -> Sentence<'static> {
    Sentence::plain("moth.feature.idempotency.unavailable.todo", "Send the same request with the same key later.")
}

/// The body goes by piece by piece, in a request or in an answer.
///
/// `moth.feature.body.too_large`
pub(crate) fn feature_body_too_large(most: impl Into<Whole>) -> Sentence<'static> {
    let most: Whole = most.into();
    let english = format!("the body is longer than its {most} bytes");
    Sentence::new("moth.feature.body.too_large", english)
        .public("most", most)
}

/// The body goes by piece by piece, in a request or in an answer.
///
/// `moth.feature.body.late`
pub(crate) const fn feature_body_late() -> Sentence<'static> {
    Sentence::plain("moth.feature.body.late", "the body took longer than it may")
}

/// The body goes by piece by piece, in a request or in an answer.
///
/// `moth.feature.body.broken`
pub(crate) const fn feature_body_broken() -> Sentence<'static> {
    Sentence::plain("moth.feature.body.broken", "the body broke off before its end")
}

/// The body goes by piece by piece, in a request or in an answer.
///
/// `moth.feature.body.shorter`
pub(crate) const fn feature_body_shorter() -> Sentence<'static> {
    Sentence::plain("moth.feature.body.shorter", "the body is shorter than it said")
}

/// The body goes by piece by piece, in a request or in an answer.
///
/// `moth.feature.body.longer`
pub(crate) const fn feature_body_longer() -> Sentence<'static> {
    Sentence::plain("moth.feature.body.longer", "the body is longer than it said")
}

/// The body goes by piece by piece, in a request or in an answer.
///
/// `moth.feature.body.gone`
pub(crate) const fn feature_body_gone() -> Sentence<'static> {
    Sentence::plain("moth.feature.body.gone", "the client the body is for went")
}

/// The body goes by piece by piece, in a request or in an answer. Content-Length is the name of a header, and stays as it is.
///
/// `moth.feature.body.what`
pub(crate) const fn feature_body_what() -> Sentence<'static> {
    Sentence::plain("moth.feature.body.what", "The body is not as long as its Content-Length says.")
}

/// The body goes by piece by piece, in a request or in an answer.
///
/// `moth.feature.body.means`
pub(crate) const fn feature_body_means() -> Sentence<'static> {
    Sentence::plain("moth.feature.body.means", "The request was not acted on as a whole one.")
}

/// The body goes by piece by piece, in a request or in an answer.
///
/// `moth.feature.body.todo`
pub(crate) const fn feature_body_todo() -> Sentence<'static> {
    Sentence::plain("moth.feature.body.todo", "Send the request again, with the length its body has.")
}
