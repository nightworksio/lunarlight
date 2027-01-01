//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-catalog`, and never by hand: a test fails
//! where the two differ.

use lunarlight_said::{Message, Says, Sentence, Whole};

/// The form is one a browser sent.
pub(crate) const fn form_too_long() -> Sentence<'static> {
    Sentence::plain("http.form.too_long", "the form is longer than is read")
}

/// The form is one a browser sent.
pub(crate) const fn form_too_many() -> Sentence<'static> {
    Sentence::plain("http.form.too_many", "the form holds more fields than are read")
}

/// The form is one a browser sent.
pub(crate) const fn form_repeated() -> Sentence<'static> {
    Sentence::plain("http.form.repeated", "more than one field has the name asked for, so which is meant cannot be told")
}

/// The body is of a form sent in parts, as a browser sends a file: a line called the boundary stands between two parts, and each part begins with headers.
pub(crate) const fn multipart_fault_too_long() -> Sentence<'static> {
    Sentence::plain("http.multipart.fault.too_long", "the body is longer than is read")
}

/// The body is of a form sent in parts, as a browser sends a file: a line called the boundary stands between two parts, and each part begins with headers.
pub(crate) const fn multipart_fault_unopened() -> Sentence<'static> {
    Sentence::plain("http.multipart.fault.unopened", "no line of the body is its boundary")
}

/// The body is of a form sent in parts, as a browser sends a file: a line called the boundary stands between two parts, and each part begins with headers.
pub(crate) const fn multipart_fault_delimiter() -> Sentence<'static> {
    Sentence::plain("http.multipart.fault.delimiter", "a line of the boundary neither starts a part nor ends the body")
}

/// The body is of a form sent in parts, as a browser sends a file: a line called the boundary stands between two parts, and each part begins with headers.
pub(crate) const fn multipart_fault_after_close() -> Sentence<'static> {
    Sentence::plain("http.multipart.fault.after_close", "a line of the boundary follows the one that ends the body")
}

/// The body is of a form sent in parts, as a browser sends a file: a line called the boundary stands between two parts, and each part begins with headers.
pub(crate) const fn multipart_fault_too_many() -> Sentence<'static> {
    Sentence::plain("http.multipart.fault.too_many", "the body holds more parts than are read")
}

/// The body is of a form sent in parts, as a browser sends a file: a line called the boundary stands between two parts, and each part begins with headers.
pub(crate) const fn multipart_fault_header_too_long() -> Sentence<'static> {
    Sentence::plain("http.multipart.fault.header_too_long", "a part's headers are longer than are read")
}

/// The body is of a form sent in parts, as a browser sends a file: a line called the boundary stands between two parts, and each part begins with headers.
pub(crate) const fn multipart_fault_header() -> Sentence<'static> {
    Sentence::plain("http.multipart.fault.header", "a line of a part's headers is no header")
}

/// The body is of a form sent in parts, as a browser sends a file: a line called the boundary stands between two parts, and each part begins with headers.
pub(crate) const fn multipart_fault_disposition() -> Sentence<'static> {
    Sentence::plain("http.multipart.fault.disposition", "a part has no one Content-Disposition of form-data that names it once")
}

/// The body is of a form sent in parts, as a browser sends a file: a line called the boundary stands between two parts, and each part begins with headers.
pub(crate) const fn multipart_fault_name_too_long() -> Sentence<'static> {
    Sentence::plain("http.multipart.fault.name_too_long", "a part's name is longer than is read")
}

/// The body is of a form sent in parts, as a browser sends a file: a line called the boundary stands between two parts, and each part begins with headers.
pub(crate) const fn multipart_fault_part_too_long() -> Sentence<'static> {
    Sentence::plain("http.multipart.fault.part_too_long", "a part's content is longer than is read")
}

/// The body is of a form sent in parts, as a browser sends a file: a line called the boundary stands between two parts, and each part begins with headers.
pub(crate) const fn multipart_fault_unclosed() -> Sentence<'static> {
    Sentence::plain("http.multipart.fault.unclosed", "the body ends before the boundary that ends its last part")
}

/// The body is of a form sent in parts, as a browser sends a file: a line called the boundary stands between two parts, and each part begins with headers.
pub(crate) const fn multipart_fault_repeated() -> Sentence<'static> {
    Sentence::plain("http.multipart.fault.repeated", "more than one part has the name asked for, so which is meant cannot be told")
}

/// The body is of a form sent in parts, as a browser sends a file: a line called the boundary stands between two parts, and each part begins with headers. The fault is a message of its own.
pub(crate) fn multipart_at<'m>(fault: &'m Sentence<'m>, at: impl Into<Whole>) -> Sentence<'m> {
    let at: Whole = at.into();
    let english = format!("{fault}, at byte {at} of the body");
    Sentence::new("http.multipart.at", english)
        .public("fault", fault)
        .public("at", at)
}

/// The body is of a form sent in parts, as a browser sends a file: a line called the boundary stands between two parts, and each part begins with headers. The fault is a message of its own, and the parts are counted from 0.
pub(crate) fn multipart_in_part<'m>(fault: &'m Sentence<'m>, at: impl Into<Whole>, part: impl Into<Whole>) -> Sentence<'m> {
    let at: Whole = at.into();
    let part: Whole = part.into();
    let english = format!("{fault}, at byte {at} of the body, in part {part}");
    Sentence::new("http.multipart.in_part", english)
        .public("fault", fault)
        .public("at", at)
        .public("part", part)
}

/// Cache-Control is the name of a header and stays as it is, as do the names between backticks.
pub(crate) const fn cache_control_empty() -> Sentence<'static> {
    Sentence::plain("http.cache_control.empty", "a Cache-Control holds a directive")
}

/// Cache-Control is the name of a header and stays as it is, as do the names between backticks.
pub(crate) fn cache_control_repeated(name: &str) -> Sentence<'_> {
    let english = format!("a Cache-Control says `{name}` twice");
    Sentence::new("http.cache_control.repeated", english)
        .public("name", name)
}

/// Cache-Control is the name of a header and stays as it is, as do the names between backticks.
pub(crate) fn cache_control_contradiction<'m>(one: &'m str, other: &'m str) -> Sentence<'m> {
    let english = format!("a Cache-Control's `{one}` contradicts its `{other}`");
    Sentence::new("http.cache_control.contradiction", english)
        .public("one", one)
        .public("other", other)
}

/// The URL is one the program was given to send a credential to.
pub(crate) const fn base_character() -> Message<'static> {
    Message::plain("http.base.character", "the URL holds a character a URL writes encoded")
}

/// ASCII is the set of plain Latin letters, and `xn--` begins a name written in it. The name lunarlight-idna is a program library.
pub(crate) const fn base_host_not_ascii() -> Message<'static> {
    Message::plain("http.base.host_not_ascii", "the URL has a host past ASCII: write it in its ASCII form (xn--), which lunarlight-idna gives")
}

/// A URL begins with its scheme, which is https or http here.
pub(crate) const fn base_scheme() -> Message<'static> {
    Message::plain("http.base.scheme", "the URL is neither https nor http")
}

/// Plain http is read by anybody on the way, so a credential is sent so to a few hosts alone.
pub(crate) const fn base_plain() -> Message<'static> {
    Message::plain("http.base.plain", "the URL is plain http to a host it may not be sent to")
}

/// A URL can hold a name and a password before its host.
pub(crate) const fn base_login() -> Message<'static> {
    Message::plain("http.base.login", "the URL has a login in it")
}

/// The host is the name of the machine a URL leads to, and the port a number after it.
pub(crate) const fn base_host() -> Message<'static> {
    Message::plain("http.base.host", "the URL has no host that every reader finds, or a port that is not a number up to 65535")
}

/// A query is what follows the question mark of a URL.
pub(crate) const fn base_query() -> Message<'static> {
    Message::plain("http.base.query", "the URL has a query")
}

/// A fragment is what follows the # of a URL.
pub(crate) const fn base_fragment() -> Message<'static> {
    Message::plain("http.base.fragment", "the URL has a fragment")
}

/// A credential is a text the program proves itself by, such as a key. It is sent in a header, a line at the head of a request.
pub(crate) const fn credential_refused() -> Message<'static> {
    Message::plain("http.credential.refused", "the credential is empty, or holds a character its header cannot carry as it is written")
}

/// The name is one a security header holds, such as the name of a group a browser reports to. A header is a line at the head of an answer.
pub(crate) const fn name_refused() -> Message<'static> {
    Message::plain("http.name.refused", "the name is empty or holds a character its header has no place for")
}

/// A credential is a text the program proves itself by, such as a key. It is sent in a header, a line at the head of a request.
pub(crate) const fn explained_credential_what() -> Sentence<'static> {
    Sentence::plain("http.explained.credential.what", "A credential could not be carried in a header as it is.")
}

/// A credential is a text the program proves itself by, such as a key. It is sent in a header, a line at the head of a request.
pub(crate) const fn explained_credential_means() -> Sentence<'static> {
    Sentence::plain("http.explained.credential.means", "No request carries it, so it is sent nowhere.")
}

/// A credential is a text the program proves itself by, such as a key. It is sent in a header, a line at the head of a request.
pub(crate) const fn explained_credential_todo() -> Sentence<'static> {
    Sentence::plain("http.explained.credential.todo", "Give it as it was issued, of printable ASCII and spaces with no space or line end at either end, as the detail says.")
}

/// A service is what a request was sent to.
pub(crate) const fn explained_service_unasked() -> Sentence<'static> {
    Sentence::plain("http.explained.service.unasked", "Nothing was asked of the service.")
}

/// A service is what a request was sent to.
pub(crate) const fn explained_service_unused() -> Sentence<'static> {
    Sentence::plain("http.explained.service.unused", "Nothing the service answered was used.")
}

/// A service is what a request was sent to.
pub(crate) const fn explained_service_unanswered_what() -> Sentence<'static> {
    Sentence::plain("http.explained.service.unanswered.what", "The service did not answer.")
}

/// The request is the one sent to a service.
pub(crate) const fn explained_service_unanswered_means() -> Sentence<'static> {
    Sentence::plain("http.explained.service.unanswered.means", "The request may or may not have reached it.")
}

/// A service is what a request was sent to.
pub(crate) const fn explained_service_unanswered_todo() -> Sentence<'static> {
    Sentence::plain("http.explained.service.unanswered.todo", "Check that the service can be reached from here, then try again.")
}

/// A service is what a request was sent to.
pub(crate) const fn explained_service_waiting_what() -> Sentence<'static> {
    Sentence::plain("http.explained.service.waiting.what", "The service asks to be left alone for a while.")
}

/// It is the service that asked to be left alone.
pub(crate) const fn explained_service_waiting_todo() -> Sentence<'static> {
    Sentence::plain("http.explained.service.waiting.todo", "Wait as long as it asked, then ask again.")
}

/// The answer is the service's.
pub(crate) const fn explained_service_unread_what() -> Sentence<'static> {
    Sentence::plain("http.explained.service.unread.what", "The service's answer cannot be read.")
}

/// A service is what a request was sent to.
pub(crate) const fn explained_service_unread_todo() -> Sentence<'static> {
    Sentence::plain("http.explained.service.unread.todo", "Try again later, and report the service if it answers the same.")
}

/// The name is one a security header holds, such as the name of a group a browser reports to.
#[cfg(feature = "problem")]
pub(crate) const fn explained_name_what() -> Sentence<'static> {
    Sentence::plain("http.explained.name.what", "A name for a security header is not written as the header takes one.")
}

/// The header is a line at the head of an answer, which tells a browser what a page may do.
#[cfg(feature = "problem")]
pub(crate) const fn explained_name_means() -> Sentence<'static> {
    Sentence::plain("http.explained.name.means", "No header holds it, and nothing was set by it.")
}

/// `csp-endpoint` is an example, and stays as it is.
#[cfg(feature = "problem")]
pub(crate) const fn explained_name_todo() -> Sentence<'static> {
    Sentence::plain("http.explained.name.todo", "Name it in letters, digits and the few signs its header takes, such as `csp-endpoint`, and in lower case for a report group or a browser's feature.")
}

/// A traceparent is a header that says which trace a request belongs to, as the standard W3C Trace Context writes it.
#[cfg(feature = "problem")]
pub(crate) const fn explained_traceparent_what() -> Sentence<'static> {
    Sentence::plain("http.explained.traceparent.what", "A traceparent could not be read.")
}

/// A span is one step of a trace, which follows a request through several services.
#[cfg(feature = "problem")]
pub(crate) const fn explained_traceparent_means() -> Sentence<'static> {
    Sentence::plain("http.explained.traceparent.means", "The request is traced as the first span of a trace of its own.")
}

/// A traceparent is a header that says which trace a request belongs to, as the standard W3C Trace Context writes it.
#[cfg(feature = "problem")]
pub(crate) const fn explained_traceparent_todo() -> Sentence<'static> {
    Sentence::plain("http.explained.traceparent.todo", "Send a traceparent as W3C Trace Context writes one.")
}

/// A tracestate is a header in which the services of a trace keep something of their own, in members such as key=value, as the standard W3C Trace Context writes it.
#[cfg(feature = "problem")]
pub(crate) const fn explained_tracestate_what() -> Sentence<'static> {
    Sentence::plain("http.explained.tracestate.what", "A tracestate could not be read.")
}

/// A tracestate is a header in which the services of a trace keep something of their own, in members such as key=value, as the standard W3C Trace Context writes it.
#[cfg(feature = "problem")]
pub(crate) const fn explained_tracestate_means() -> Sentence<'static> {
    Sentence::plain("http.explained.tracestate.means", "The trace is carried on without what the services before kept of their own.")
}

/// A tracestate is a header in which the services of a trace keep something of their own, in members such as key=value, as the standard W3C Trace Context writes it.
#[cfg(feature = "problem")]
pub(crate) const fn explained_tracestate_todo() -> Sentence<'static> {
    Sentence::plain("http.explained.tracestate.todo", "Send a tracestate as W3C Trace Context writes one.")
}

/// The service is what a request was sent to. The reason is the program's own words, in English.
pub(crate) fn unanswered_unsendable<'m>(url: &'m str, reason: &'m str) -> Message<'m> {
    let english = format!("{url} cannot be sent as it is written: {reason}");
    Message::new("http.unanswered.unsendable", english)
        .private("url", url)
        .private("reason", reason)
}

/// The service is what a request was sent to. The reason is the program's own words, in English.
pub(crate) fn unanswered_refused<'m>(url: &'m str, reason: &'m str) -> Message<'m> {
    let english = format!("{url} may not be reached: {reason}");
    Message::new("http.unanswered.refused", english)
        .private("url", url)
        .private("reason", reason)
}

/// The service is what a request was sent to. The reason is the program's own words, in English.
pub(crate) fn unanswered_unconnected<'m>(url: &'m str, reason: &'m str) -> Message<'m> {
    let english = format!("{url} could not be reached: {reason}");
    Message::new("http.unanswered.unconnected", english)
        .private("url", url)
        .private("reason", reason)
}

/// The service is what a request was sent to. The reason is the program's own words, in English.
pub(crate) fn unanswered_broken<'m>(url: &'m str, reason: &'m str) -> Message<'m> {
    let english = format!("{url} broke off before it answered: {reason}");
    Message::new("http.unanswered.broken", english)
        .private("url", url)
        .private("reason", reason)
}

/// The service is what a request was sent to. The reason is the program's own words, in English.
pub(crate) fn unanswered_timed_out<'m>(url: &'m str, reason: &'m str) -> Message<'m> {
    let english = format!("{url} did not answer in time: {reason}");
    Message::new("http.unanswered.timed_out", english)
        .private("url", url)
        .private("reason", reason)
}

/// A service is what a request was sent to. The fault is a message of its own. Unanswered is one of the messages under `unanswered`.
pub(crate) fn answer_unanswered<'m>(fault: &'m dyn Says, unanswered: &'m dyn Says) -> Message<'m> {
    let english = format!("{fault}: {unanswered}");
    Message::new("http.answer.unanswered", english)
        .public("fault", fault.said())
        .public("unanswered", unanswered.said())
}

/// The fault is a message of its own, and says that an answer is longer than is read.
pub(crate) fn answer_limit(fault: &dyn Says, most: impl Into<Whole>) -> Message<'_> {
    let most: Whole = most.into();
    let english = if most.get() == 1 {
        format!("{fault}, which is {most} byte")
    } else {
        format!("{fault}, which is {most} bytes")
    };
    Message::new("http.answer.limit", english)
        .public("fault", fault.said())
        .public("most", most)
}

/// A service is what a request was sent to. The fault is a message of its own. The status is the number a service answers with.
pub(crate) fn answer_status(fault: &dyn Says, status: impl Into<Whole>) -> Message<'_> {
    let status: Whole = status.into();
    let english = format!("{fault} ({status})");
    Message::new("http.answer.status", english)
        .public("fault", fault.said())
        .public("status", status)
}

/// The fault is a message of its own. What is said is what the service answered of it, in its own words.
pub(crate) fn answer_said<'m>(fault: &'m dyn Says, said: &'m str) -> Message<'m> {
    let english = format!("{fault}: {said}");
    Message::new("http.answer.said", english)
        .public("fault", fault.said())
        .private("said", said)
}

/// A traceparent is a header that says which trace a request belongs to, as the standard W3C Trace Context writes it.
pub(crate) const fn traceparent_malformed() -> Message<'static> {
    Message::plain("http.traceparent.malformed", "the traceparent is not of the form W3C Trace Context writes")
}

/// A traceparent is a header that says which trace a request belongs to, as the standard W3C Trace Context writes it.
pub(crate) const fn traceparent_forbidden_version() -> Message<'static> {
    Message::plain("http.traceparent.forbidden_version", "the traceparent is of the version ff, which is none")
}

/// A traceparent is a header that says which trace a request belongs to, as the standard W3C Trace Context writes it. The flags are its last field.
pub(crate) const fn traceparent_trailing() -> Message<'static> {
    Message::plain("http.traceparent.trailing", "the traceparent of version 00 has more after its flags")
}

/// A traceparent is a header that says which trace a request belongs to, as the standard W3C Trace Context writes it.
pub(crate) const fn traceparent_zero_trace_id() -> Message<'static> {
    Message::plain("http.traceparent.zero_trace_id", "the traceparent names a trace that is all zero")
}

/// A traceparent is a header that says which trace a request belongs to, as the standard W3C Trace Context writes it. The parent is the part of the trace the request was made in.
pub(crate) const fn traceparent_zero_parent_id() -> Message<'static> {
    Message::plain("http.traceparent.zero_parent_id", "the traceparent names a parent that is all zero")
}

/// A tracestate is a header in which the services of a trace keep something of their own, in members such as key=value, as the standard W3C Trace Context writes it.
pub(crate) const fn tracestate_member() -> Message<'static> {
    Message::plain("http.tracestate.member", "a member of the tracestate has no `=`")
}

/// A tracestate is a header in which the services of a trace keep something of their own, in members such as key=value, as the standard W3C Trace Context writes it.
pub(crate) const fn tracestate_key() -> Message<'static> {
    Message::plain("http.tracestate.key", "a key of the tracestate is not of the form W3C Trace Context writes")
}

/// A tracestate is a header in which the services of a trace keep something of their own, in members such as key=value, as the standard W3C Trace Context writes it.
pub(crate) const fn tracestate_value() -> Message<'static> {
    Message::plain("http.tracestate.value", "a value of the tracestate is not of the form W3C Trace Context writes")
}

/// A tracestate is a header in which the services of a trace keep something of their own, in members such as key=value, as the standard W3C Trace Context writes it.
pub(crate) const fn tracestate_repeated() -> Message<'static> {
    Message::plain("http.tracestate.repeated", "a key of the tracestate is given twice")
}

/// A tracestate is a header in which the services of a trace keep something of their own, in members such as key=value, as the standard W3C Trace Context writes it.
pub(crate) const fn tracestate_too_many() -> Message<'static> {
    Message::plain("http.tracestate.too_many", "the tracestate holds more than 32 members")
}
