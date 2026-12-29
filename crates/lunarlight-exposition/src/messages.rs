//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-catalog`, and never by hand: a test fails
//! where the two differ.

use lunarlight_said::{Message, Says, Whole};
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// Metrics are numbers a program tells of itself, each a line of a text it answers with.
pub(crate) fn kind_too_large(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("the text is larger than the {most} bytes that are read");
    Message::new("exposition.kind.too_large", english)
        .public("most", most)
}

/// A family is a metric with all its lines.
pub(crate) fn kind_too_many_families(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("the text has more families than the {most} that are read");
    Message::new("exposition.kind.too_many_families", english)
        .public("most", most)
}

/// A sample is one line of a metric: its name, its labels and its value.
pub(crate) fn kind_too_many_samples(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("the text has more samples than the {most} that are read");
    Message::new("exposition.kind.too_many_samples", english)
        .public("most", most)
}

/// A label is a name with a value that tells the lines of one metric apart.
pub(crate) fn kind_too_many_labels(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("there are more labels than the {most} that are read");
    Message::new("exposition.kind.too_many_labels", english)
        .public("most", most)
}

/// A label is a name with a value that tells the lines of one metric apart. A help is the sentence that explains a metric.
pub(crate) fn kind_text_too_long(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("a name, a value of a label or a help is longer than the {most} bytes that are read");
    Message::new("exposition.kind.text_too_long", english)
        .public("most", most)
}

/// Metrics are numbers a program tells of itself, each a line of a text it answers with. UTF-8 is the name of an encoding.
pub(crate) const fn kind_not_text() -> Message<'static> {
    Message::plain("exposition.kind.not_text", "the text is not UTF-8")
}

/// Metrics are numbers a program tells of itself, each a line of a text it answers with.
pub(crate) const fn kind_syntax() -> Message<'static> {
    Message::plain("exposition.kind.syntax", "the line is not written as the format writes one")
}

/// Metrics are numbers a program tells of itself, each a line of a text it answers with. The type says how its numbers are counted.
pub(crate) const fn kind_unknown_type() -> Message<'static> {
    Message::plain("exposition.kind.unknown_type", "the format has no metric of this type")
}

/// Metrics are numbers a program tells of itself, each a line of a text it answers with. The unit is what it counts, such as `seconds`.
pub(crate) const fn kind_unit() -> Message<'static> {
    Message::plain("exposition.kind.unit", "the metric's name does not end with its unit")
}

/// A sample is one line of a metric: its name, its labels and its value.
pub(crate) const fn kind_no_name() -> Message<'static> {
    Message::plain("exposition.kind.no_name", "the sample names no metric")
}

/// A sample is one line of a metric: its name, its labels and its value.
pub(crate) const fn kind_name_twice() -> Message<'static> {
    Message::plain("exposition.kind.name_twice", "the sample names its metric twice")
}

/// A label is a name with a value that tells the lines of one metric apart.
pub(crate) const fn kind_repeated_label() -> Message<'static> {
    Message::plain("exposition.kind.repeated_label", "a label is given twice")
}

/// A sample is one line of a metric: its name, its labels and its value.
pub(crate) const fn kind_number() -> Message<'static> {
    Message::plain("exposition.kind.number", "the value is not a number")
}

/// A sample is one line of a metric: its name, its labels and its value. A timestamp is the moment it was measured.
pub(crate) const fn kind_timestamp() -> Message<'static> {
    Message::plain("exposition.kind.timestamp", "the timestamp is not one")
}

/// Metrics are numbers a program tells of itself, each a line of a text it answers with. `# EOF` is the last line of a whole one.
pub(crate) const fn kind_no_end() -> Message<'static> {
    Message::plain("exposition.kind.no_end", "the text does not end with # EOF")
}

/// Metrics are numbers a program tells of itself, each a line of a text it answers with. `# EOF` is the last line of a whole one.
pub(crate) const fn kind_after_end() -> Message<'static> {
    Message::plain("exposition.kind.after_end", "something follows # EOF")
}

/// A media type is what an answer says its content is, such as `text/plain`.
pub(crate) const fn media_unnamed() -> Message<'static> {
    Message::plain("exposition.media.unnamed", "the metrics have no media type")
}

/// A media type is what an answer says its content is, such as `text/plain`. Protocol buffers are a form that is not text.
pub(crate) const fn media_protobuf() -> Message<'static> {
    Message::plain("exposition.media.protobuf", "the metrics are in protocol buffers, which are not read")
}

/// A media type is what an answer says its content is, such as `text/plain`. `OpenMetrics` is a format for metrics.
pub(crate) const fn media_experimental() -> Message<'static> {
    Message::plain("exposition.media.experimental", "the metrics are in OpenMetrics 2.0, which is experimental and not read")
}

/// A media type is what an answer says its content is, such as `text/plain`.
pub(crate) const fn media_other() -> Message<'static> {
    Message::plain("exposition.media.other", "the media type is no format of metrics")
}

/// A family is a metric with all its lines.
pub(crate) const fn write_kind_empty_name() -> Message<'static> {
    Message::plain("exposition.write_kind.empty_name", "the family has no name")
}

/// A label is a name with a value that tells the lines of one metric apart. `__name__` is the label that holds a metric's name.
pub(crate) const fn write_kind_name_label() -> Message<'static> {
    Message::plain("exposition.write_kind.name_label", "a label is written __name__, which holds the metric's name")
}

/// A family is a metric with all its lines. A name is written with a `_` for each character older readers do not take.
pub(crate) const fn write_kind_written_alike() -> Message<'static> {
    Message::plain("exposition.write_kind.written_alike", "the family's name is written as an earlier family's")
}

/// A label is a name with a value that tells the lines of one metric apart.
pub(crate) const fn write_kind_empty_label() -> Message<'static> {
    Message::plain("exposition.write_kind.empty_label", "a label has no name")
}

/// A sample is one line of a metric, and its part which of the metric's numbers it is, such as a bucket of a histogram. The type says how its numbers are counted.
pub(crate) const fn write_kind_foreign_part() -> Message<'static> {
    Message::plain("exposition.write_kind.foreign_part", "a sample is a part the family's type does not have")
}

/// A family is a metric with all its lines. The number is its place among those handed to be written, counted from 0. The fault is a message of its own.
pub(crate) fn in_family(family: impl Into<Whole>, fault: &dyn Says) -> Message<'_> {
    let family: Whole = family.into();
    let english = format!("family {family}: {fault}");
    Message::new("exposition.in_family", english)
        .public("family", family)
        .public("fault", fault.said())
}

/// Metrics are numbers a program tells of itself, each a line of a text it answers with.
#[cfg(feature = "problem")]
pub(crate) const fn explained_what() -> Sentence<'static> {
    Sentence::plain("exposition.explained.what", "The metrics cannot be read.")
}

/// Metrics are numbers a program tells of itself, each a line of a text it answers with.
#[cfg(feature = "problem")]
pub(crate) const fn explained_means() -> Sentence<'static> {
    Sentence::plain("exposition.explained.means", "No metric was taken from the answer.")
}

/// A label is a name with a value that tells the lines of one metric apart. The limit is one of whoever reads them.
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_larger() -> Sentence<'static> {
    Sentence::plain("exposition.explained.todo.larger", "Look for a label whose values never repeat, or raise the limit if there is none.")
}

/// Metrics are numbers a program tells of itself, each a line of a text it answers with.
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_no_end() -> Sentence<'static> {
    Sentence::plain("exposition.explained.todo.no_end", "Ask again: the answer may have been cut short.")
}

/// Metrics are numbers a program tells of itself, each a line of a text it answers with.
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_other() -> Sentence<'static> {
    Sentence::plain("exposition.explained.todo.other", "Mend the line in the program that writes it.")
}

/// A media type is what an answer says its content is, such as `text/plain`.
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_unnamed() -> Sentence<'static> {
    Sentence::plain("exposition.explained.todo.unnamed", "Have the program send the media type of its format, or say which it is.")
}

/// `Accept` is the header that says which formats an answer may be in. `OpenMetrics` is a format for metrics.
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_unread() -> Sentence<'static> {
    Sentence::plain("exposition.explained.todo.unread", "Ask for OpenMetrics 1.0 or the text format in the Accept header.")
}

/// Metrics are numbers a program tells of itself, each a line of a text it answers with.
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_elsewhere() -> Sentence<'static> {
    Sentence::plain("exposition.explained.todo.elsewhere", "Check that the address is the one the metrics are served at.")
}

/// Metrics are numbers a program tells of itself, each a line of a text it answers with.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unwritten_what() -> Sentence<'static> {
    Sentence::plain("exposition.explained.unwritten.what", "The metrics cannot be written.")
}

/// Metrics are numbers a program tells of itself, each a line of a text it answers with.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unwritten_means() -> Sentence<'static> {
    Sentence::plain("exposition.explained.unwritten.means", "No metric was served.")
}

/// A family is a metric with all its lines.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unwritten_todo() -> Sentence<'static> {
    Sentence::plain("exposition.explained.unwritten.todo", "Mend the family in the program that makes it.")
}
