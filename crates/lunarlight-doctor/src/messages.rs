//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-catalog`, and never by hand: a test fails
//! where the two differ.

use lunarlight_said::{Message, Whole};
#[cfg(all(feature = "problem", feature = "redact"))]
use lunarlight_said::Sentence;

/// The name is the report's, such as acme doctor; each number is of the checks that came out that way.
pub(crate) fn counted(name: &str, failed: impl Into<Whole>, warned: impl Into<Whole>, ok: impl Into<Whole>, skipped: impl Into<Whole>) -> Message<'_> {
    let failed: Whole = failed.into();
    let warned: Whole = warned.into();
    let ok: Whole = ok.into();
    let skipped: Whole = skipped.into();
    let english = format!("{name}: {failed} failed, {warned} warned, {ok} ok, {skipped} skipped");
    Message::new("doctor.counted", english)
        .public("name", name)
        .public("failed", failed)
        .public("warned", warned)
        .public("ok", ok)
        .public("skipped", skipped)
}

/// Each number is of the checks that came out that way.
#[cfg(feature = "ci")]
pub(crate) fn tally(failed: impl Into<Whole>, warned: impl Into<Whole>, ok: impl Into<Whole>, skipped: impl Into<Whole>) -> Message<'static> {
    let failed: Whole = failed.into();
    let warned: Whole = warned.into();
    let ok: Whole = ok.into();
    let skipped: Whole = skipped.into();
    let english = format!("{failed} failed, {warned} warned, {ok} ok, {skipped} skipped");
    Message::new("doctor.tally", english)
        .public("failed", failed)
        .public("warned", warned)
        .public("ok", ok)
        .public("skipped", skipped)
}

/// A report written within a number of bytes leaves out the checks that do not fit.
#[cfg(feature = "ci")]
pub(crate) fn left_out(limit: impl Into<Whole>, left: impl Into<Whole>, total: impl Into<Whole>) -> Message<'static> {
    let limit: Whole = limit.into();
    let left: Whole = left.into();
    let total: Whole = total.into();
    let english = format!("Left out to fit in {limit} bytes: {left} of {total} checks.");
    Message::new("doctor.left_out", english)
        .public("limit", limit)
        .public("left", left)
        .public("total", total)
}

/// It is said of a check that was given a time to answer within. ms is milliseconds, and stays as it is.
pub(crate) fn late_what(millis: impl Into<Whole>) -> Message<'static> {
    let millis: Whole = millis.into();
    let english = format!("The check gave no answer within {millis} ms.");
    Message::new("doctor.late.what", english)
        .public("millis", millis)
}

/// It is what it means that a check did not answer in time.
pub(crate) const fn late_means() -> Message<'static> {
    Message::plain("doctor.late.means", "What it looks at may wait on a service that does not answer, so what it would have found is not known.")
}

/// It is what to do about a check that did not answer in time.
pub(crate) const fn late_todo() -> Message<'static> {
    Message::plain("doctor.late.todo", "Find out what it waits on, or give it more time.")
}

/// It names a part of a finding, before what it says. What is what the check saw.
pub(crate) const fn field_what() -> Message<'static> {
    Message::plain("doctor.field.what", "what")
}

/// It names a part of a finding, before what it says. Means is what it means.
pub(crate) const fn field_means() -> Message<'static> {
    Message::plain("doctor.field.means", "means")
}

/// It names a part of a finding, before what it says. Todo is what to do about it.
pub(crate) const fn field_todo() -> Message<'static> {
    Message::plain("doctor.field.todo", "todo")
}

/// It names a part of a finding, before what it says. At is where in a file it points.
pub(crate) const fn field_at() -> Message<'static> {
    Message::plain("doctor.field.at", "at")
}

/// It names a part of a finding, before what it says. The id is the check's own name.
#[cfg(feature = "ci")]
pub(crate) const fn field_id() -> Message<'static> {
    Message::plain("doctor.field.id", "id")
}

/// It names a part of a finding, before what it says. Evidence is what the check saw that led to its finding.
#[cfg(feature = "ci")]
pub(crate) const fn field_evidence() -> Message<'static> {
    Message::plain("doctor.field.evidence", "evidence")
}

/// It describes, in a SARIF report, the folder the doctor looks at. SARIF is a format for the findings of a tool.
#[cfg(feature = "ci")]
pub(crate) const fn root() -> Message<'static> {
    Message::plain("doctor.root", "The root of what the doctor looks at, which every file is written from.")
}

/// The object is JSON of the application's own, which a report holds beside its checks.
#[cfg(all(feature = "problem", feature = "redact"))]
pub(crate) const fn explained_unkept() -> Sentence<'static> {
    Sentence::plain("doctor.explained.unkept", "The object was not kept, and the report stays as it was.")
}

/// The object is JSON of the application's own, which a report holds beside its checks. A known secret is one the application handed over to be looked for.
#[cfg(all(feature = "problem", feature = "redact"))]
pub(crate) const fn explained_leak_what() -> Sentence<'static> {
    Sentence::plain("doctor.explained.leak.what", "The application's object holds a known secret.")
}

/// The object is JSON of the application's own, which a report holds beside its checks.
#[cfg(all(feature = "problem", feature = "redact"))]
pub(crate) const fn explained_leak_todo() -> Sentence<'static> {
    Sentence::plain("doctor.explained.leak.todo", "Take the secret out of the object, and say that one is set in place of what it is.")
}

/// The object is JSON of the application's own, which a report holds beside its checks. JSON is the name of a format, and stays as it is.
#[cfg(all(feature = "problem", feature = "redact"))]
pub(crate) const fn explained_json_what() -> Sentence<'static> {
    Sentence::plain("doctor.explained.json.what", "The application's object is not JSON a report keeps.")
}

/// The object is JSON of the application's own, which a report holds beside its checks. JSON is the name of a format, and a key the name of a value in it.
#[cfg(all(feature = "problem", feature = "redact"))]
pub(crate) const fn explained_json_todo() -> Sentence<'static> {
    Sentence::plain("doctor.explained.json.todo", "Hand over one JSON object with each key once, as the detail says where it is not.")
}
