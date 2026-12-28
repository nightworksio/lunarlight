//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::{Message, Says, Whole};
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// The query is one of `PromQL`, the language of Prometheus.
pub(crate) fn kind_too_long(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("the query is longer than the {most} bytes that are read");
    Message::new("promql.kind.too_long", english)
        .public("most", most)
}

/// The query is one of `PromQL`, whose expressions stand within each other.
pub(crate) fn kind_too_deep(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("the query nests deeper than the {most} levels that are read");
    Message::new("promql.kind.too_deep", english)
        .public("most", most)
}

/// `PromQL` is the language of Prometheus, of which not all is read.
pub(crate) const fn kind_syntax() -> Message<'static> {
    Message::plain("promql.kind.syntax", "the query is not PromQL here")
}

/// It is said of a place in the query where a number stands.
pub(crate) const fn kind_number() -> Message<'static> {
    Message::plain("promql.kind.number", "the number is not one")
}

/// It is said of a place in the query where a length of time stands, such as 5m.
pub(crate) const fn kind_duration() -> Message<'static> {
    Message::plain("promql.kind.duration", "the length of time is not one that is read here")
}

/// It is said of a place in the query where a text stands.
pub(crate) const fn kind_text() -> Message<'static> {
    Message::plain("promql.kind.text", "the text between quotes is not one")
}

/// It is said of a place in the query where a function is called.
pub(crate) const fn kind_unknown_function() -> Message<'static> {
    Message::plain("promql.kind.unknown_function", "no function has this name")
}

/// The name is of a function or another part of the language that Prometheus may still change.
pub(crate) fn kind_experimental(name: &str) -> Message<'_> {
    let english = format!("{name} is experimental in Prometheus and is not read");
    Message::new("promql.kind.experimental", english)
        .public("name", name)
}

/// It is said of a place in the query, where a number is wanted and series stand, or the other way round.
pub(crate) const fn kind_type() -> Message<'static> {
    Message::plain("promql.kind.type", "the expression is of another type than is wanted here")
}

/// It is said of a place in the query where a function is called.
pub(crate) const fn kind_argument_count() -> Message<'static> {
    Message::plain("promql.kind.argument_count", "the number of arguments is another than is wanted")
}

/// A selector picks series by the metric they are of and by their labels.
pub(crate) const fn kind_selector() -> Message<'static> {
    Message::plain("promql.kind.selector", "the selector names its metric twice, or would select every series there is")
}

/// A modifier is a word such as `offset`, after what it changes.
pub(crate) const fn kind_modifier() -> Message<'static> {
    Message::plain("promql.kind.modifier", "the modifier means nothing here, or is given twice")
}

/// An operator is a mark such as +, and its operands what stands on both sides of it.
pub(crate) const fn kind_matching() -> Message<'static> {
    Message::plain("promql.kind.matching", "the operator is not used between such operands in this way")
}

/// A label is a name with a value that a series is known by.
pub(crate) const fn kind_label() -> Message<'static> {
    Message::plain("promql.kind.label", "the label has no name")
}

/// A regular expression is a way to write a pattern, and RE2 the name of the syntax it is read in.
pub(crate) const fn kind_regex() -> Message<'static> {
    Message::plain("promql.kind.regex", "the regular expression is not one of RE2's")
}

/// A regular expression is a way to write a pattern, and is turned into a form a program matches by.
pub(crate) fn kind_regex_too_large(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("a regular expression compiles to more than the {most} bytes it may take");
    Message::new("promql.kind.regex_too_large", english)
        .public("most", most)
}

/// A regular expression is a way to write a pattern.
pub(crate) fn kind_too_many_regexes(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("the query has more regular expressions than the {most} that are read");
    Message::new("promql.kind.too_many_regexes", english)
        .public("most", most)
}

/// A query is answered from a start to an end, at steps of one length.
pub(crate) const fn kind_range() -> Message<'static> {
    Message::plain("promql.kind.range", "the end is before the start, or the steps have no length")
}

/// A query is answered from a start to an end, at steps of one length.
pub(crate) fn kind_too_many_steps(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("the query has more steps than the {most} that are answered");
    Message::new("promql.kind.too_many_steps", english)
        .public("most", most)
}

/// A series is the numbers of one measurement over time.
pub(crate) fn kind_too_many_series(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("the query has more series than the {most} it may");
    Message::new("promql.kind.too_many_series", english)
        .public("most", most)
}

/// A sample is one number of a series, with its time.
pub(crate) fn kind_too_many_samples(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("the query needs more samples than the {most} it may");
    Message::new("promql.kind.too_many_samples", english)
        .public("most", most)
}

/// A sample is one number of a series, with its time, and a window the stretch of time a function looks at.
pub(crate) fn kind_too_many_reads(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("the query looks at more samples in its windows than the {most} it may");
    Message::new("promql.kind.too_many_reads", english)
        .public("most", most)
}

/// A regular expression is a way to write a pattern, and a label a name with a value that a series is known by.
pub(crate) fn kind_too_much_work(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("the query's regular expressions read more bytes of labels than the {most} they may");
    Message::new("promql.kind.too_much_work", english)
        .public("most", most)
}

/// The time is what the application gives a query.
pub(crate) const fn kind_timed_out() -> Message<'static> {
    Message::plain("promql.kind.timed_out", "the query took longer than it may")
}

/// A label is a name with a value that a series is known by.
pub(crate) const fn kind_same_labels() -> Message<'static> {
    Message::plain("promql.kind.same_labels", "two series of the answer have the same labels")
}

/// It is said of an operator between two sets of series, whose labels say which belong together.
pub(crate) const fn kind_many_to_many() -> Message<'static> {
    Message::plain("promql.kind.many_to_many", "several series on the one side have the labels that are matched")
}

/// `group_left` and `group_right` are words of the language and stay as they are.
pub(crate) const fn kind_multiple_matches() -> Message<'static> {
    Message::plain("promql.kind.multiple_matches", "several series match one, which group_left or group_right has to allow")
}

/// It is said of a function such as `topk`, that keeps the largest of some series.
pub(crate) const fn kind_parameter() -> Message<'static> {
    Message::plain("promql.kind.parameter", "the number of series to keep is not a whole one")
}

/// `anchored` and `smoothed` are words of the language and stay as they are.
pub(crate) const fn kind_extended() -> Message<'static> {
    Message::plain("promql.kind.extended", "anchored and smoothed are for the functions that measure growth alone")
}

/// What is one of the messages under `kind` or `samples`. The line and the column are where in the query it is.
pub(crate) fn at(line: impl Into<Whole>, column: impl Into<Whole>, what: &dyn Says) -> Message<'_> {
    let line: Whole = line.into();
    let column: Whole = column.into();
    let english = format!("{line}:{column}: {what}");
    Message::new("promql.at", english)
        .public("line", line)
        .public("column", column)
        .public("what", what.said())
}

/// A series is the numbers of one measurement over time.
pub(crate) const fn samples_too_many_series() -> Message<'static> {
    Message::plain("promql.samples.too_many_series", "more series match than the query may read")
}

/// A sample is one number of a series, with its time.
pub(crate) const fn samples_too_many_samples() -> Message<'static> {
    Message::plain("promql.samples.too_many_samples", "more samples match than the query may read")
}

/// A regular expression is a way to write a pattern.
pub(crate) const fn samples_too_much_work() -> Message<'static> {
    Message::plain("promql.samples.too_much_work", "the query's regular expressions read more than they may")
}

/// A sample is one number of a series, with its time, and a store holds them.
pub(crate) const fn samples_unavailable() -> Message<'static> {
    Message::plain("promql.samples.unavailable", "the samples cannot be reached")
}

/// A sample is one number of a series, with its time, and a store holds them.
pub(crate) const fn samples_failed() -> Message<'static> {
    Message::plain("promql.samples.failed", "the samples could not be read")
}

/// A series is the numbers of one measurement over time.
pub(crate) fn memory_full(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("there is room for {most} series and no more");
    Message::new("promql.memory.full", english)
        .public("most", most)
}

/// A series is the numbers of one measurement over time, and a target what they are measured of, such as a server.
pub(crate) fn memory_target_full(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("there is room for {most} series of one target and no more");
    Message::new("promql.memory.target_full", english)
        .public("most", most)
}

/// A label is a name with a value that a series is known by.
pub(crate) fn memory_too_long(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("the labels of a series are longer than {most} bytes");
    Message::new("promql.memory.too_long", english)
        .public("most", most)
}

/// A sample is one number of a series, with its time, and they are kept in order.
pub(crate) const fn memory_too_late() -> Message<'static> {
    Message::plain("promql.memory.too_late", "the series has a sample as late as this one")
}

/// The query is one of `PromQL`, the language of Prometheus.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unread() -> Sentence<'static> {
    Sentence::plain("promql.explained.unread", "The query cannot be read.")
}

/// The query is one of `PromQL`, the language of Prometheus.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unworked() -> Sentence<'static> {
    Sentence::plain("promql.explained.unworked", "The query could not be worked out.")
}

/// The query is one of `PromQL`, the language of Prometheus.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unanswered() -> Sentence<'static> {
    Sentence::plain("promql.explained.unanswered", "The query has no answer.")
}

/// It is a function or another part of the language that Prometheus may still change.
#[cfg(feature = "problem")]
pub(crate) const fn explained_experimental() -> Sentence<'static> {
    Sentence::plain("promql.explained.experimental", "Write the query without it: only the stable language is read.")
}

/// It is said of a query that was too large to read.
#[cfg(feature = "problem")]
pub(crate) const fn explained_split() -> Sentence<'static> {
    Sentence::plain("promql.explained.split", "Split the query, or raise the limit.")
}

/// The range is from when to when a query is answered, and a step the time between two answers.
#[cfg(feature = "problem")]
pub(crate) const fn explained_steps() -> Sentence<'static> {
    Sentence::plain("promql.explained.steps", "Ask for a shorter range or a longer step.")
}

/// A series is the numbers of one measurement over time. The range is from when to when a query is answered, and a step the time between two answers.
#[cfg(feature = "problem")]
pub(crate) const fn explained_fewer() -> Sentence<'static> {
    Sentence::plain("promql.explained.fewer", "Match fewer series, or ask for a shorter range or a longer step.")
}

/// A metric is what is measured, by its name. A regular expression is a way to write a pattern.
#[cfg(feature = "problem")]
pub(crate) const fn explained_lighter() -> Sentence<'static> {
    Sentence::plain("promql.explained.lighter", "Say which metric is meant, or write a shorter regular expression.")
}

/// A label is a name with a value that a series is known by.
#[cfg(feature = "problem")]
pub(crate) const fn explained_label() -> Sentence<'static> {
    Sentence::plain("promql.explained.label", "Keep a label that tells the series apart.")
}

/// A label is a name with a value that a series is known by, and `sum` and `max` are words of the language.
#[cfg(feature = "problem")]
pub(crate) const fn explained_matching() -> Sentence<'static> {
    Sentence::plain("promql.explained.matching", "Match on more labels, or bring the series together with sum or max first.")
}

/// It is the detail that names the place, a sentence beside this one.
#[cfg(feature = "problem")]
pub(crate) const fn explained_mend() -> Sentence<'static> {
    Sentence::plain("promql.explained.mend", "Mend the query at the place it names.")
}

/// A sample is one number of a series, with its time.
#[cfg(feature = "problem")]
pub(crate) const fn explained_samples_what() -> Sentence<'static> {
    Sentence::plain("promql.explained.samples.what", "The samples could not be read.")
}

/// A series is the numbers of one measurement over time. The range is from when to when a query is answered.
#[cfg(feature = "problem")]
pub(crate) const fn explained_samples_fewer() -> Sentence<'static> {
    Sentence::plain("promql.explained.samples.fewer", "Match fewer series, or ask for a shorter range.")
}

/// It is said where the store of the samples could not be reached.
#[cfg(feature = "problem")]
pub(crate) const fn explained_samples_later() -> Sentence<'static> {
    Sentence::plain("promql.explained.samples.later", "Ask again in a while.")
}

/// The store holds the samples, and says what is wrong in a log of its own.
#[cfg(feature = "problem")]
pub(crate) const fn explained_samples_store() -> Sentence<'static> {
    Sentence::plain("promql.explained.samples.store", "Look at what the store says of itself.")
}

/// A sample is one number of a series, with its time, and the store holds them.
#[cfg(feature = "problem")]
pub(crate) const fn explained_memory_what() -> Sentence<'static> {
    Sentence::plain("promql.explained.memory.what", "The store did not take a sample.")
}

/// A sample is one number of a series, with its time.
#[cfg(feature = "problem")]
pub(crate) const fn explained_memory_means() -> Sentence<'static> {
    Sentence::plain("promql.explained.memory.means", "The samples were not kept.")
}

/// A label is a name with a value that a series is known by. One whose values never repeat makes a new series each time.
#[cfg(feature = "problem")]
pub(crate) const fn explained_memory_full() -> Sentence<'static> {
    Sentence::plain("promql.explained.memory.full", "Look for a label whose values never repeat, let go of old samples, or raise the limit.")
}

/// A target is what is measured, such as a server, and a label a name with a value that a series is known by.
#[cfg(feature = "problem")]
pub(crate) const fn explained_memory_target_full() -> Sentence<'static> {
    Sentence::plain("promql.explained.memory.target_full", "Look at what the target calls its series and drop the label that never repeats, or raise the limit of a target.")
}

/// A label is a name with a value that a series is known by.
#[cfg(feature = "problem")]
pub(crate) const fn explained_memory_too_long() -> Sentence<'static> {
    Sentence::plain("promql.explained.memory.too_long", "Look for a label that holds a text, or raise the limit.")
}

/// A sample is one number of a series, with its time.
#[cfg(feature = "problem")]
pub(crate) const fn explained_memory_too_late() -> Sentence<'static> {
    Sentence::plain("promql.explained.memory.too_late", "Hand the samples of a series over in the order of their moments.")
}
