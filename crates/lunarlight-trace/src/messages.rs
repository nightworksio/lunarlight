//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::{Message, Says, Whole};
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// A traceparent is a header that says which trace a request belongs to, as the standard W3C Trace Context writes it.
pub(crate) const fn traceparent_malformed() -> Message<'static> {
    Message::plain("trace.traceparent.malformed", "the traceparent is not of the form W3C Trace Context writes")
}

/// A traceparent is a header that says which trace a request belongs to, as the standard W3C Trace Context writes it.
pub(crate) const fn traceparent_forbidden_version() -> Message<'static> {
    Message::plain("trace.traceparent.forbidden_version", "the traceparent is of the version ff, which is none")
}

/// A traceparent is a header that says which trace a request belongs to, as the standard W3C Trace Context writes it. The flags are its last field.
pub(crate) const fn traceparent_trailing() -> Message<'static> {
    Message::plain("trace.traceparent.trailing", "the traceparent of version 00 has more after its flags")
}

/// A traceparent is a header that says which trace a request belongs to, as the standard W3C Trace Context writes it.
pub(crate) const fn traceparent_zero_trace_id() -> Message<'static> {
    Message::plain("trace.traceparent.zero_trace_id", "the traceparent names a trace that is all zero")
}

/// A traceparent is a header that says which trace a request belongs to, as the standard W3C Trace Context writes it. The parent is the part of the trace the request was made in.
pub(crate) const fn traceparent_zero_parent_id() -> Message<'static> {
    Message::plain("trace.traceparent.zero_parent_id", "the traceparent names a parent that is all zero")
}

/// A tracestate is a header in which the services of a trace keep something of their own, in members such as key=value, as the standard W3C Trace Context writes it.
pub(crate) const fn tracestate_member() -> Message<'static> {
    Message::plain("trace.tracestate.member", "a member of the tracestate has no `=`")
}

/// A tracestate is a header in which the services of a trace keep something of their own, in members such as key=value, as the standard W3C Trace Context writes it.
pub(crate) const fn tracestate_key() -> Message<'static> {
    Message::plain("trace.tracestate.key", "a key of the tracestate is not of the form W3C Trace Context writes")
}

/// A tracestate is a header in which the services of a trace keep something of their own, in members such as key=value, as the standard W3C Trace Context writes it.
pub(crate) const fn tracestate_value() -> Message<'static> {
    Message::plain("trace.tracestate.value", "a value of the tracestate is not of the form W3C Trace Context writes")
}

/// A tracestate is a header in which the services of a trace keep something of their own, in members such as key=value, as the standard W3C Trace Context writes it.
pub(crate) const fn tracestate_repeated() -> Message<'static> {
    Message::plain("trace.tracestate.repeated", "a key of the tracestate is given twice")
}

/// A tracestate is a header in which the services of a trace keep something of their own, in members such as key=value, as the standard W3C Trace Context writes it.
pub(crate) const fn tracestate_too_many() -> Message<'static> {
    Message::plain("trace.tracestate.too_many", "the tracestate holds more than 32 members")
}

/// A collector is the service the records of what a program did are sent to. How it did not answer is a word of the program, such as `timed_out`, and what was lost one of the messages under `lost`.
pub(crate) fn export_unanswered<'m>(how: &'m str, lost: &'m dyn Says) -> Message<'m> {
    let english = format!("the collector did not answer ({how}), and {lost}");
    Message::new("trace.export.unanswered", english)
        .public("how", how)
        .public("lost", lost.said())
}

/// A collector is the service the records of what a program did are sent to. The status is the number it answered with, and what was lost one of the messages under `lost`.
pub(crate) fn export_refused(status: impl Into<Whole>, lost: &dyn Says) -> Message<'_> {
    let status: Whole = status.into();
    let english = format!("the collector answered {status}, and {lost}");
    Message::new("trace.export.refused", english)
        .public("status", status)
        .public("lost", lost.said())
}

/// A collector is the service the records of what a program did are sent to. gRPC is a way services speak to each other, its status a number, and what was lost one of the messages under `lost`.
pub(crate) fn export_failed(status: impl Into<Whole>, lost: &dyn Says) -> Message<'_> {
    let status: Whole = status.into();
    let english = format!("the collector answered with gRPC status {status}, and {lost}");
    Message::new("trace.export.failed", english)
        .public("status", status)
        .public("lost", lost.said())
}

/// It ends the messages under `export`, and is said of records of what a program did, a word of the standard OpenTelemetry for each kind.
pub(crate) fn lost_traces(records: impl Into<Whole>) -> Message<'static> {
    let records: Whole = records.into();
    let english = format!("{records} spans were lost");
    Message::new("trace.lost.traces", english)
        .public("records", records)
}

/// It ends the messages under `export`, and is said of records of what a program did, a word of the standard OpenTelemetry for each kind.
pub(crate) fn lost_metrics(records: impl Into<Whole>) -> Message<'static> {
    let records: Whole = records.into();
    let english = format!("{records} data points were lost");
    Message::new("trace.lost.metrics", english)
        .public("records", records)
}

/// It ends the messages under `export`, and is said of records of what a program did, a word of the standard OpenTelemetry for each kind.
pub(crate) fn lost_logs(records: impl Into<Whole>) -> Message<'static> {
    let records: Whole = records.into();
    let english = format!("{records} log records were lost");
    Message::new("trace.lost.logs", english)
        .public("records", records)
}

/// A collector is the service the records of what a program did are sent to.
#[cfg(feature = "problem")]
pub(crate) const fn explained_export_later_what() -> Sentence<'static> {
    Sentence::plain("trace.explained.export.later.what", "The collector could not take what was sent now.")
}

/// What is held are records of what a program did that wait to be sent.
#[cfg(feature = "problem")]
pub(crate) const fn explained_export_later_todo() -> Sentence<'static> {
    Sentence::plain("trace.explained.export.later.todo", "Wait, and send what is held again.")
}

/// It is said of records of what a program did.
#[cfg(feature = "problem")]
pub(crate) const fn explained_export_means() -> Sentence<'static> {
    Sentence::plain("trace.explained.export.means", "What was sent is counted as failed, and is not sent again.")
}

/// A collector is the service the records of what a program did are sent to.
#[cfg(feature = "problem")]
pub(crate) const fn explained_export_refused_what() -> Sentence<'static> {
    Sentence::plain("trace.explained.export.refused.what", "The collector did not take what was sent.")
}

/// A collector is the service the records of what a program did are sent to. A signal is a kind of record: a trace, a metric or a log.
#[cfg(feature = "problem")]
pub(crate) const fn explained_export_refused_todo() -> Sentence<'static> {
    Sentence::plain("trace.explained.export.refused.todo", "Send to the collector's address for the signal, with the headers it asks for.")
}

/// A traceparent is a header that says which trace a request belongs to, as the standard W3C Trace Context writes it.
#[cfg(feature = "problem")]
pub(crate) const fn explained_traceparent_what() -> Sentence<'static> {
    Sentence::plain("trace.explained.traceparent.what", "A traceparent could not be read.")
}

/// A span is one step of a trace, which follows a request through several services.
#[cfg(feature = "problem")]
pub(crate) const fn explained_traceparent_means() -> Sentence<'static> {
    Sentence::plain("trace.explained.traceparent.means", "The request is traced as the first span of a trace of its own.")
}

/// A traceparent is a header that says which trace a request belongs to, as the standard W3C Trace Context writes it.
#[cfg(feature = "problem")]
pub(crate) const fn explained_traceparent_todo() -> Sentence<'static> {
    Sentence::plain("trace.explained.traceparent.todo", "Send a traceparent as W3C Trace Context writes one.")
}

/// A tracestate is a header in which the services of a trace keep something of their own, in members such as key=value, as the standard W3C Trace Context writes it.
#[cfg(feature = "problem")]
pub(crate) const fn explained_tracestate_what() -> Sentence<'static> {
    Sentence::plain("trace.explained.tracestate.what", "A tracestate could not be read.")
}

/// A tracestate is a header in which the services of a trace keep something of their own, in members such as key=value, as the standard W3C Trace Context writes it.
#[cfg(feature = "problem")]
pub(crate) const fn explained_tracestate_means() -> Sentence<'static> {
    Sentence::plain("trace.explained.tracestate.means", "The trace is carried on without what the services before kept of their own.")
}

/// A tracestate is a header in which the services of a trace keep something of their own, in members such as key=value, as the standard W3C Trace Context writes it.
#[cfg(feature = "problem")]
pub(crate) const fn explained_tracestate_todo() -> Sentence<'static> {
    Sentence::plain("trace.explained.tracestate.todo", "Send a tracestate as W3C Trace Context writes one.")
}
