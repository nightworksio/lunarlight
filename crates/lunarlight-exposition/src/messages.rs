//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::{Message, Whole};
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// Metrics are numbers a program tells of itself, each a line of a text it answers with.
///
/// `exposition.kind.too_large`
pub(crate) fn kind_too_large(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("the text is larger than the {most} bytes that are read");
    Message::new("exposition.kind.too_large", english)
        .public("most", most)
}

/// A family is a metric with all its lines.
///
/// `exposition.kind.too_many_families`
pub(crate) fn kind_too_many_families(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("the text has more families than the {most} that are read");
    Message::new("exposition.kind.too_many_families", english)
        .public("most", most)
}

/// A sample is one line of a metric: its name, its labels and its value.
///
/// `exposition.kind.too_many_samples`
pub(crate) fn kind_too_many_samples(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("the text has more samples than the {most} that are read");
    Message::new("exposition.kind.too_many_samples", english)
        .public("most", most)
}

/// A label is a name with a value that tells the lines of one metric apart.
///
/// `exposition.kind.too_many_labels`
pub(crate) fn kind_too_many_labels(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("there are more labels than the {most} that are read");
    Message::new("exposition.kind.too_many_labels", english)
        .public("most", most)
}

/// A label is a name with a value that tells the lines of one metric apart. A help is the sentence that explains a metric.
///
/// `exposition.kind.text_too_long`
pub(crate) fn kind_text_too_long(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("a name, a value of a label or a help is longer than the {most} bytes that are read");
    Message::new("exposition.kind.text_too_long", english)
        .public("most", most)
}

/// Metrics are numbers a program tells of itself, each a line of a text it answers with. UTF-8 is the name of an encoding.
///
/// `exposition.kind.not_text`
pub(crate) const fn kind_not_text() -> Message<'static> {
    Message::plain("exposition.kind.not_text", "the text is not UTF-8")
}

/// Metrics are numbers a program tells of itself, each a line of a text it answers with.
///
/// `exposition.kind.syntax`
pub(crate) const fn kind_syntax() -> Message<'static> {
    Message::plain("exposition.kind.syntax", "the line is not written as the format writes one")
}

/// Metrics are numbers a program tells of itself, each a line of a text it answers with. The type says how its numbers are counted.
///
/// `exposition.kind.unknown_type`
pub(crate) const fn kind_unknown_type() -> Message<'static> {
    Message::plain("exposition.kind.unknown_type", "the format has no metric of this type")
}

/// Metrics are numbers a program tells of itself, each a line of a text it answers with. The unit is what it counts, such as `seconds`.
///
/// `exposition.kind.unit`
pub(crate) const fn kind_unit() -> Message<'static> {
    Message::plain("exposition.kind.unit", "the metric's name does not end with its unit")
}

/// A sample is one line of a metric: its name, its labels and its value.
///
/// `exposition.kind.no_name`
pub(crate) const fn kind_no_name() -> Message<'static> {
    Message::plain("exposition.kind.no_name", "the sample names no metric")
}

/// A sample is one line of a metric: its name, its labels and its value.
///
/// `exposition.kind.name_twice`
pub(crate) const fn kind_name_twice() -> Message<'static> {
    Message::plain("exposition.kind.name_twice", "the sample names its metric twice")
}

/// A label is a name with a value that tells the lines of one metric apart.
///
/// `exposition.kind.repeated_label`
pub(crate) const fn kind_repeated_label() -> Message<'static> {
    Message::plain("exposition.kind.repeated_label", "a label is given twice")
}

/// A sample is one line of a metric: its name, its labels and its value.
///
/// `exposition.kind.number`
pub(crate) const fn kind_number() -> Message<'static> {
    Message::plain("exposition.kind.number", "the value is not a number")
}

/// A sample is one line of a metric: its name, its labels and its value. A timestamp is the moment it was measured.
///
/// `exposition.kind.timestamp`
pub(crate) const fn kind_timestamp() -> Message<'static> {
    Message::plain("exposition.kind.timestamp", "the timestamp is not one")
}

/// Metrics are numbers a program tells of itself, each a line of a text it answers with. `# EOF` is the last line of a whole one.
///
/// `exposition.kind.no_end`
pub(crate) const fn kind_no_end() -> Message<'static> {
    Message::plain("exposition.kind.no_end", "the text does not end with # EOF")
}

/// Metrics are numbers a program tells of itself, each a line of a text it answers with. `# EOF` is the last line of a whole one.
///
/// `exposition.kind.after_end`
pub(crate) const fn kind_after_end() -> Message<'static> {
    Message::plain("exposition.kind.after_end", "something follows # EOF")
}

/// A media type is what an answer says its content is, such as `text/plain`.
///
/// `exposition.media.unnamed`
pub(crate) const fn media_unnamed() -> Message<'static> {
    Message::plain("exposition.media.unnamed", "the metrics have no media type")
}

/// A media type is what an answer says its content is, such as `text/plain`. Protocol buffers are a form that is not text.
///
/// `exposition.media.protobuf`
pub(crate) const fn media_protobuf() -> Message<'static> {
    Message::plain("exposition.media.protobuf", "the metrics are in protocol buffers, which are not read")
}

/// A media type is what an answer says its content is, such as `text/plain`. `OpenMetrics` is a format for metrics.
///
/// `exposition.media.experimental`
pub(crate) const fn media_experimental() -> Message<'static> {
    Message::plain("exposition.media.experimental", "the metrics are in OpenMetrics 2.0, which is experimental and not read")
}

/// A media type is what an answer says its content is, such as `text/plain`.
///
/// `exposition.media.other`
pub(crate) const fn media_other() -> Message<'static> {
    Message::plain("exposition.media.other", "the media type is no format of metrics")
}

/// Metrics are numbers a program tells of itself, each a line of a text it answers with.
///
/// `exposition.explained.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_what() -> Sentence<'static> {
    Sentence::plain("exposition.explained.what", "The metrics cannot be read.")
}

/// Metrics are numbers a program tells of itself, each a line of a text it answers with.
///
/// `exposition.explained.means`
#[cfg(feature = "problem")]
pub(crate) const fn explained_means() -> Sentence<'static> {
    Sentence::plain("exposition.explained.means", "No metric was taken from the answer.")
}

/// A label is a name with a value that tells the lines of one metric apart. The limit is one of whoever reads them.
///
/// `exposition.explained.todo.larger`
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_larger() -> Sentence<'static> {
    Sentence::plain("exposition.explained.todo.larger", "Look for a label whose values never repeat, or raise the limit if there is none.")
}

/// Metrics are numbers a program tells of itself, each a line of a text it answers with.
///
/// `exposition.explained.todo.no_end`
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_no_end() -> Sentence<'static> {
    Sentence::plain("exposition.explained.todo.no_end", "Ask again: the answer may have been cut short.")
}

/// Metrics are numbers a program tells of itself, each a line of a text it answers with.
///
/// `exposition.explained.todo.other`
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_other() -> Sentence<'static> {
    Sentence::plain("exposition.explained.todo.other", "Mend the line in the program that writes it.")
}

/// A media type is what an answer says its content is, such as `text/plain`.
///
/// `exposition.explained.todo.unnamed`
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_unnamed() -> Sentence<'static> {
    Sentence::plain("exposition.explained.todo.unnamed", "Have the program send the media type of its format, or say which it is.")
}

/// `Accept` is the header that says which formats an answer may be in. `OpenMetrics` is a format for metrics.
///
/// `exposition.explained.todo.unread`
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_unread() -> Sentence<'static> {
    Sentence::plain("exposition.explained.todo.unread", "Ask for OpenMetrics 1.0 or the text format in the Accept header.")
}

/// Metrics are numbers a program tells of itself, each a line of a text it answers with.
///
/// `exposition.explained.todo.elsewhere`
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_elsewhere() -> Sentence<'static> {
    Sentence::plain("exposition.explained.todo.elsewhere", "Check that the address is the one the metrics are served at.")
}
