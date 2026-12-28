//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::{Message, Says, Whole};
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// The document is what somebody sent as an event.
pub(crate) const fn kind_json() -> Message<'static> {
    Message::plain("cloudevents.kind.json", "the document is not JSON")
}

/// The name is of an attribute of an event, or of a member of the JSON it is written in.
pub(crate) const fn kind_repeated() -> Message<'static> {
    Message::plain("cloudevents.kind.repeated", "a name is given twice")
}

/// An event says that something happened, and is what somebody sent.
pub(crate) const fn kind_too_large() -> Message<'static> {
    Message::plain("cloudevents.kind.too_large", "the event is longer than is read")
}

/// The document is JSON, whose lists and objects stand within each other.
pub(crate) const fn kind_too_deep() -> Message<'static> {
    Message::plain("cloudevents.kind.too_deep", "the document nests deeper than is read")
}

/// An event says that something happened, and an extension is an attribute of it that the standard does not name.
pub(crate) const fn kind_too_many_extensions() -> Message<'static> {
    Message::plain("cloudevents.kind.too_many_extensions", "the event has more extensions than are read")
}

/// A batch is a list of events sent in one.
pub(crate) const fn kind_too_many_events() -> Message<'static> {
    Message::plain("cloudevents.kind.too_many_events", "the batch has more events than are read")
}

/// The document is what somebody sent as an event.
pub(crate) const fn kind_not_an_event() -> Message<'static> {
    Message::plain("cloudevents.kind.not_an_event", "the document is no JSON object")
}

/// The document is what somebody sent as a list of events.
pub(crate) const fn kind_not_a_batch() -> Message<'static> {
    Message::plain("cloudevents.kind.not_a_batch", "the document is no JSON array")
}

/// The message carries an event, and its mode is whether its attributes are in the headers or in the body.
pub(crate) const fn kind_mode() -> Message<'static> {
    Message::plain("cloudevents.kind.mode", "the message is in a mode or a format that is not read")
}

/// An attribute is a name with a value that says something of an event.
pub(crate) const fn kind_missing() -> Message<'static> {
    Message::plain("cloudevents.kind.missing", "a required attribute is missing")
}

/// An attribute is a name with a value that says something of an event.
pub(crate) const fn kind_empty() -> Message<'static> {
    Message::plain("cloudevents.kind.empty", "the attribute is empty")
}

/// The version is that of the standard the event is written by.
pub(crate) const fn kind_spec_version() -> Message<'static> {
    Message::plain("cloudevents.kind.spec_version", "the event is of another version than 1.0")
}

/// An attribute is a name with a value that says something of an event. CloudEvents is the name of the standard it is written by.
pub(crate) const fn kind_name() -> Message<'static> {
    Message::plain("cloudevents.kind.name", "an attribute's name is not one CloudEvents allows")
}

/// An attribute is a name with a value that says something of an event, and its type is whether that is a text, a number or something else.
pub(crate) const fn kind_type() -> Message<'static> {
    Message::plain("cloudevents.kind.type", "the attribute is of a type it does not have")
}

/// An attribute is a name with a value that says something of an event.
pub(crate) const fn kind_characters() -> Message<'static> {
    Message::plain("cloudevents.kind.characters", "the attribute holds a character none may hold")
}

/// The header is one of a request that carries an event, and holds an attribute of it.
pub(crate) const fn kind_escape() -> Message<'static> {
    Message::plain("cloudevents.kind.escape", "the header's value is not escaped as an attribute's is")
}

/// An attribute is a name with a value that says something of an event. RFC 3986 is the standard an address is written by.
pub(crate) const fn kind_uri() -> Message<'static> {
    Message::plain("cloudevents.kind.uri", "the attribute is no URI as RFC 3986 writes one")
}

/// An attribute is a name with a value that says something of an event. A media type says what kind of data something is, such as text/plain.
pub(crate) const fn kind_media_type() -> Message<'static> {
    Message::plain("cloudevents.kind.media_type", "the attribute is no media type")
}

/// An attribute is a name with a value that says something of an event. RFC 3339 is the standard a moment is written by.
pub(crate) const fn kind_time() -> Message<'static> {
    Message::plain("cloudevents.kind.time", "the attribute is no moment as RFC 3339 writes one")
}

/// The data is that of an event. A media type says what kind of data something is, such as text/plain.
pub(crate) const fn kind_data() -> Message<'static> {
    Message::plain("cloudevents.kind.data", "the data is not of its media type")
}

/// The data is that of an event, which may be given as it is or as base64.
pub(crate) const fn kind_both_data() -> Message<'static> {
    Message::plain("cloudevents.kind.both_data", "the event holds its data twice")
}

/// The data is that of an event. The name base64 is of a way to write bytes as text.
pub(crate) const fn kind_base64() -> Message<'static> {
    Message::plain("cloudevents.kind.base64", "the data is not base64")
}

/// The data is that of an event. A character encoding is a way to write text as bytes, such as UTF-8.
pub(crate) const fn kind_charset() -> Message<'static> {
    Message::plain("cloudevents.kind.charset", "the data is in a character encoding that is not written")
}

/// What is one of the messages under `kind`. The attribute is the name of the one it is about.
pub(crate) fn part_attribute<'m>(attribute: &'m str, what: &'m dyn Says) -> Message<'m> {
    let english = format!("{attribute}: {what}");
    Message::new("cloudevents.part.attribute", english)
        .public("attribute", attribute)
        .public("what", what.said())
}

/// What is a message of its own that says what is wrong with an event. The number is the event's place in the list it was sent in, counted from 0.
pub(crate) fn part_event(event: impl Into<Whole>, what: &dyn Says) -> Message<'_> {
    let event: Whole = event.into();
    let english = format!("event {event}: {what}");
    Message::new("cloudevents.part.event", english)
        .public("event", event)
        .public("what", what.said())
}

/// An event says that something happened, and is what somebody sent.
#[cfg(feature = "problem")]
pub(crate) const fn explained_what() -> Sentence<'static> {
    Sentence::plain("cloudevents.explained.what", "The event cannot be taken.")
}

/// CloudEvents is the name of the standard an event is written by.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unread_means() -> Sentence<'static> {
    Sentence::plain("cloudevents.explained.unread.means", "What was sent is not an event as CloudEvents 1.0 writes one.")
}

/// A batch is a list of events sent in one. An attribute says something of an event.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unread_todo() -> Sentence<'static> {
    Sentence::plain("cloudevents.explained.unread.todo", "Send one event as JSON, a batch of them where batches are asked for, or an event's attributes as headers.")
}

/// The application is the one the event was sent to.
#[cfg(feature = "problem")]
pub(crate) const fn explained_larger_means() -> Sentence<'static> {
    Sentence::plain("cloudevents.explained.larger.means", "The event is larger than this application reads.")
}

/// A batch is a list of events sent in one.
#[cfg(feature = "problem")]
pub(crate) const fn explained_larger_todo() -> Sentence<'static> {
    Sentence::plain("cloudevents.explained.larger.todo", "Send less in one event, or fewer events in one batch, or raise the limit.")
}

/// An attribute is a name with a value that says something of an event. CloudEvents is the name of the standard it is written by.
#[cfg(feature = "problem")]
pub(crate) const fn explained_attribute_means() -> Sentence<'static> {
    Sentence::plain("cloudevents.explained.attribute.means", "An attribute of the event is not as CloudEvents 1.0 asks.")
}

/// An attribute is a name with a value that says something of an event. The detail is a sentence beside this one.
#[cfg(feature = "problem")]
pub(crate) const fn explained_attribute_todo() -> Sentence<'static> {
    Sentence::plain("cloudevents.explained.attribute.todo", "Correct the attribute the detail names, and send the event again.")
}

/// A media type says what kind of data something is, such as text/plain.
#[cfg(feature = "problem")]
pub(crate) const fn explained_data_means() -> Sentence<'static> {
    Sentence::plain("cloudevents.explained.data.means", "The data of the event is not what its media type says it is.")
}

/// `datacontenttype` is the name of the attribute that says what kind of data an event holds, and stays as it is.
#[cfg(feature = "problem")]
pub(crate) const fn explained_data_todo() -> Sentence<'static> {
    Sentence::plain("cloudevents.explained.data.todo", "Correct the data or `datacontenttype`, and send the event again.")
}
