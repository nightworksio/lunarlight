//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::{Sentence, Whole};

/// The form is one a browser sent.
///
/// `http.form.too_long`
pub(crate) const fn form_too_long() -> Sentence<'static> {
    Sentence::plain("http.form.too_long", "the form is longer than is read")
}

/// The form is one a browser sent.
///
/// `http.form.too_many`
pub(crate) const fn form_too_many() -> Sentence<'static> {
    Sentence::plain("http.form.too_many", "the form holds more fields than are read")
}

/// The form is one a browser sent.
///
/// `http.form.repeated`
pub(crate) const fn form_repeated() -> Sentence<'static> {
    Sentence::plain("http.form.repeated", "more than one field has the name asked for, so which is meant cannot be told")
}

/// The body is of a form sent in parts, as a browser sends a file: a line called the boundary stands between two parts, and each part begins with headers.
///
/// `http.multipart.fault.too_long`
pub(crate) const fn multipart_fault_too_long() -> Sentence<'static> {
    Sentence::plain("http.multipart.fault.too_long", "the body is longer than is read")
}

/// The body is of a form sent in parts, as a browser sends a file: a line called the boundary stands between two parts, and each part begins with headers.
///
/// `http.multipart.fault.unopened`
pub(crate) const fn multipart_fault_unopened() -> Sentence<'static> {
    Sentence::plain("http.multipart.fault.unopened", "no line of the body is its boundary")
}

/// The body is of a form sent in parts, as a browser sends a file: a line called the boundary stands between two parts, and each part begins with headers.
///
/// `http.multipart.fault.delimiter`
pub(crate) const fn multipart_fault_delimiter() -> Sentence<'static> {
    Sentence::plain("http.multipart.fault.delimiter", "a line of the boundary neither starts a part nor ends the body")
}

/// The body is of a form sent in parts, as a browser sends a file: a line called the boundary stands between two parts, and each part begins with headers.
///
/// `http.multipart.fault.after_close`
pub(crate) const fn multipart_fault_after_close() -> Sentence<'static> {
    Sentence::plain("http.multipart.fault.after_close", "a line of the boundary follows the one that ends the body")
}

/// The body is of a form sent in parts, as a browser sends a file: a line called the boundary stands between two parts, and each part begins with headers.
///
/// `http.multipart.fault.too_many`
pub(crate) const fn multipart_fault_too_many() -> Sentence<'static> {
    Sentence::plain("http.multipart.fault.too_many", "the body holds more parts than are read")
}

/// The body is of a form sent in parts, as a browser sends a file: a line called the boundary stands between two parts, and each part begins with headers.
///
/// `http.multipart.fault.header_too_long`
pub(crate) const fn multipart_fault_header_too_long() -> Sentence<'static> {
    Sentence::plain("http.multipart.fault.header_too_long", "a part's headers are longer than are read")
}

/// The body is of a form sent in parts, as a browser sends a file: a line called the boundary stands between two parts, and each part begins with headers.
///
/// `http.multipart.fault.header`
pub(crate) const fn multipart_fault_header() -> Sentence<'static> {
    Sentence::plain("http.multipart.fault.header", "a line of a part's headers is no header")
}

/// The body is of a form sent in parts, as a browser sends a file: a line called the boundary stands between two parts, and each part begins with headers.
///
/// `http.multipart.fault.disposition`
pub(crate) const fn multipart_fault_disposition() -> Sentence<'static> {
    Sentence::plain("http.multipart.fault.disposition", "a part has no one Content-Disposition of form-data that names it once")
}

/// The body is of a form sent in parts, as a browser sends a file: a line called the boundary stands between two parts, and each part begins with headers.
///
/// `http.multipart.fault.name_too_long`
pub(crate) const fn multipart_fault_name_too_long() -> Sentence<'static> {
    Sentence::plain("http.multipart.fault.name_too_long", "a part's name is longer than is read")
}

/// The body is of a form sent in parts, as a browser sends a file: a line called the boundary stands between two parts, and each part begins with headers.
///
/// `http.multipart.fault.part_too_long`
pub(crate) const fn multipart_fault_part_too_long() -> Sentence<'static> {
    Sentence::plain("http.multipart.fault.part_too_long", "a part's content is longer than is read")
}

/// The body is of a form sent in parts, as a browser sends a file: a line called the boundary stands between two parts, and each part begins with headers.
///
/// `http.multipart.fault.unclosed`
pub(crate) const fn multipart_fault_unclosed() -> Sentence<'static> {
    Sentence::plain("http.multipart.fault.unclosed", "the body ends before the boundary that ends its last part")
}

/// The body is of a form sent in parts, as a browser sends a file: a line called the boundary stands between two parts, and each part begins with headers.
///
/// `http.multipart.fault.repeated`
pub(crate) const fn multipart_fault_repeated() -> Sentence<'static> {
    Sentence::plain("http.multipart.fault.repeated", "more than one part has the name asked for, so which is meant cannot be told")
}

/// The body is of a form sent in parts, as a browser sends a file: a line called the boundary stands between two parts, and each part begins with headers. The fault is a message of its own.
///
/// `http.multipart.at`
pub(crate) fn multipart_at<'m>(fault: &'m Sentence<'m>, at: impl Into<Whole>) -> Sentence<'m> {
    let at: Whole = at.into();
    let english = format!("{fault}, at byte {at} of the body");
    Sentence::new("http.multipart.at", english)
        .public("fault", fault)
        .public("at", at)
}

/// The body is of a form sent in parts, as a browser sends a file: a line called the boundary stands between two parts, and each part begins with headers. The fault is a message of its own, and the parts are counted from 0.
///
/// `http.multipart.in_part`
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
///
/// `http.cache_control.empty`
pub(crate) const fn cache_control_empty() -> Sentence<'static> {
    Sentence::plain("http.cache_control.empty", "a Cache-Control holds a directive")
}

/// Cache-Control is the name of a header and stays as it is, as do the names between backticks.
///
/// `http.cache_control.repeated`
pub(crate) fn cache_control_repeated(name: &str) -> Sentence<'_> {
    let english = format!("a Cache-Control says `{name}` twice");
    Sentence::new("http.cache_control.repeated", english)
        .public("name", name)
}

/// Cache-Control is the name of a header and stays as it is, as do the names between backticks.
///
/// `http.cache_control.contradiction`
pub(crate) fn cache_control_contradiction<'m>(one: &'m str, other: &'m str) -> Sentence<'m> {
    let english = format!("a Cache-Control's `{one}` contradicts its `{other}`");
    Sentence::new("http.cache_control.contradiction", english)
        .public("one", one)
        .public("other", other)
}
