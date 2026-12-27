//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::{Message, Says, Whole};
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// A calendar file holds a calendar and its events, a property on each line.
///
/// `ical.kind.too_large`
pub(crate) const fn kind_too_large() -> Message<'static> {
    Message::plain("ical.kind.too_large", "the file is larger than is read")
}

/// A calendar file holds a calendar and its events, a property on each line.
///
/// `ical.kind.line_too_long`
pub(crate) const fn kind_line_too_long() -> Message<'static> {
    Message::plain("ical.kind.line_too_long", "a line is longer than is read")
}

/// A component is a part of a calendar file, such as an event, and holds properties.
///
/// `ical.kind.too_many_components`
pub(crate) const fn kind_too_many_components() -> Message<'static> {
    Message::plain("ical.kind.too_many_components", "the file has more components than are read")
}

/// A component is a part of a calendar file, such as an event, and holds properties.
///
/// `ical.kind.too_many_properties`
pub(crate) const fn kind_too_many_properties() -> Message<'static> {
    Message::plain("ical.kind.too_many_properties", "the file has more properties than are read")
}

/// A parameter says more of a property, such as the time zone of a time.
///
/// `ical.kind.too_many_params`
pub(crate) const fn kind_too_many_params() -> Message<'static> {
    Message::plain("ical.kind.too_many_params", "the file has more parameter values than are read")
}

/// A component is a part of a calendar file, such as an event, and holds properties.
///
/// `ical.kind.too_deep`
pub(crate) const fn kind_too_deep() -> Message<'static> {
    Message::plain("ical.kind.too_deep", "components nest deeper than is read")
}

/// A calendar file holds a calendar and its events, a property on each line. UTF-8 is the name of an encoding.
///
/// `ical.kind.not_text`
pub(crate) const fn kind_not_text() -> Message<'static> {
    Message::plain("ical.kind.not_text", "a line is not UTF-8")
}

/// A calendar file holds a calendar and its events, a property on each line. The standard calls such a line a content line.
///
/// `ical.kind.syntax`
pub(crate) const fn kind_syntax() -> Message<'static> {
    Message::plain("ical.kind.syntax", "a line is not a content line")
}

/// A component is a part of a calendar file, such as an event, and holds properties.
///
/// `ical.kind.unclosed`
pub(crate) const fn kind_unclosed() -> Message<'static> {
    Message::plain("ical.kind.unclosed", "a component is not ended")
}

/// A component is a part of a calendar file, such as an event, and holds properties. END is the word the file ends one with.
///
/// `ical.kind.mismatched`
pub(crate) const fn kind_mismatched() -> Message<'static> {
    Message::plain("ical.kind.mismatched", "an END ends no component begun")
}

/// A component is a part of a calendar file, such as an event, and holds properties.
///
/// `ical.kind.outside`
pub(crate) const fn kind_outside() -> Message<'static> {
    Message::plain("ical.kind.outside", "a property is outside every component")
}

/// A calendar file holds a calendar and its events, a property on each line.
///
/// `ical.kind.empty`
pub(crate) const fn kind_empty() -> Message<'static> {
    Message::plain("ical.kind.empty", "the file holds no calendar")
}

/// A component is a part of a calendar file, such as an event, and holds properties. VCALENDAR is the word the file names a calendar by.
///
/// `ical.kind.not_calendar`
pub(crate) const fn kind_not_calendar() -> Message<'static> {
    Message::plain("ical.kind.not_calendar", "a component outside every other is not a VCALENDAR")
}

/// A calendar file holds a calendar and its events, a property on each line.
///
/// `ical.kind.several`
pub(crate) const fn kind_several() -> Message<'static> {
    Message::plain("ical.kind.several", "the file holds more than one calendar")
}

/// A value is what a property holds, such as a date.
///
/// `ical.kind.value`
pub(crate) const fn kind_value() -> Message<'static> {
    Message::plain("ical.kind.value", "a value cannot be read or written as its type")
}

/// It is said of an event in a calendar.
///
/// `ical.kind.end_and_duration`
pub(crate) const fn kind_end_and_duration() -> Message<'static> {
    Message::plain("ical.kind.end_and_duration", "an event has both an end and a duration")
}

/// A time zone is such as Europe/Amsterdam.
///
/// `ical.kind.zone`
pub(crate) const fn kind_zone() -> Message<'static> {
    Message::plain("ical.kind.zone", "a time zone is neither defined nor known")
}

/// It is said of a time in a calendar.
///
/// `ical.kind.year`
pub(crate) const fn kind_year() -> Message<'static> {
    Message::plain("ical.kind.year", "a time is outside the years 0 to 9999")
}

/// It is the name of a component, a property or a parameter.
///
/// `ical.kind.name`
pub(crate) const fn kind_name() -> Message<'static> {
    Message::plain("ical.kind.name", "a name is not letters, digits and -")
}

/// A control character is one that is not shown.
///
/// `ical.kind.control`
pub(crate) const fn kind_control() -> Message<'static> {
    Message::plain("ical.kind.control", "a value holds a control character")
}

/// What is one of the messages under `kind`. The number is the most that is read.
///
/// `ical.part.bytes`
pub(crate) fn part_bytes(what: &dyn Says, most: impl Into<Whole>) -> Message<'_> {
    let most: Whole = most.into();
    let english = if most.get() == 1 {
        format!("{what}, which is {most} byte")
    } else {
        format!("{what}, which is {most} bytes")
    };
    Message::new("ical.part.bytes", english)
        .public("what", what.said())
        .public("most", most)
}

/// What is one of the messages under `kind`. The number is the most that is read.
///
/// `ical.part.components`
pub(crate) fn part_components(what: &dyn Says, most: impl Into<Whole>) -> Message<'_> {
    let most: Whole = most.into();
    let english = if most.get() == 1 {
        format!("{what}, which is {most} component")
    } else {
        format!("{what}, which is {most} components")
    };
    Message::new("ical.part.components", english)
        .public("what", what.said())
        .public("most", most)
}

/// What is one of the messages under `kind`. The number is the most that is read.
///
/// `ical.part.properties`
pub(crate) fn part_properties(what: &dyn Says, most: impl Into<Whole>) -> Message<'_> {
    let most: Whole = most.into();
    let english = if most.get() == 1 {
        format!("{what}, which is {most} property")
    } else {
        format!("{what}, which is {most} properties")
    };
    Message::new("ical.part.properties", english)
        .public("what", what.said())
        .public("most", most)
}

/// What is one of the messages under `kind`. The number is the most that is read.
///
/// `ical.part.values`
pub(crate) fn part_values(what: &dyn Says, most: impl Into<Whole>) -> Message<'_> {
    let most: Whole = most.into();
    let english = if most.get() == 1 {
        format!("{what}, which is {most} value")
    } else {
        format!("{what}, which is {most} values")
    };
    Message::new("ical.part.values", english)
        .public("what", what.said())
        .public("most", most)
}

/// What is one of the messages under `kind`. The number is the most that is read.
///
/// `ical.part.levels`
pub(crate) fn part_levels(what: &dyn Says, most: impl Into<Whole>) -> Message<'_> {
    let most: Whole = most.into();
    let english = if most.get() == 1 {
        format!("{what}, which is {most} level")
    } else {
        format!("{what}, which is {most} levels")
    };
    Message::new("ical.part.levels", english)
        .public("what", what.said())
        .public("most", most)
}

/// A calendar file holds a calendar and its events, a property on each line.
///
/// `ical.explained.read`
#[cfg(feature = "problem")]
pub(crate) const fn explained_read() -> Sentence<'static> {
    Sentence::plain("ical.explained.read", "The calendar file cannot be read.")
}

/// A calendar file holds a calendar and its events, a property on each line.
///
/// `ical.explained.write`
#[cfg(feature = "problem")]
pub(crate) const fn explained_write() -> Sentence<'static> {
    Sentence::plain("ical.explained.write", "The calendar cannot be written.")
}

/// It is what follows from the calendar not being written.
///
/// `ical.explained.unwritten`
#[cfg(feature = "problem")]
pub(crate) const fn explained_unwritten() -> Sentence<'static> {
    Sentence::plain("ical.explained.unwritten", "No calendar file was written.")
}

/// UTF-8 is the name of an encoding, which a program asks for when it saves a file.
///
/// `ical.explained.todo.not_text`
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_not_text() -> Sentence<'static> {
    Sentence::plain("ical.explained.todo.not_text", "Save the calendar as UTF-8, and send it again.")
}

/// It is said to whoever sent the file.
///
/// `ical.explained.todo.calendar`
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_calendar() -> Sentence<'static> {
    Sentence::plain("ical.explained.todo.calendar", "Check that it is the calendar file you meant, holding one calendar.")
}

/// A component is a part of a calendar file, such as an event, and holds properties.
///
/// `ical.explained.todo.name`
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_name() -> Sentence<'static> {
    Sentence::plain("ical.explained.todo.name", "Name each component, property and parameter with letters, digits and -.")
}

/// A VTIMEZONE is the component that describes a time zone, and stays as it is.
///
/// `ical.explained.todo.zone`
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_zone() -> Sentence<'static> {
    Sentence::plain("ical.explained.todo.zone", "Define the zone in the file with a VTIMEZONE, or name one the time zone database has.")
}

/// It is said of a time in a calendar.
///
/// `ical.explained.todo.year`
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_year() -> Sentence<'static> {
    Sentence::plain("ical.explained.todo.year", "Give a time between the years 0 and 9999.")
}

/// A control character is one that is not shown, and to escape it is to write it as other characters.
///
/// `ical.explained.todo.control`
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_control() -> Sentence<'static> {
    Sentence::plain("ical.explained.todo.control", "Take the control characters out of the value, or write it as a text, which escapes them.")
}
