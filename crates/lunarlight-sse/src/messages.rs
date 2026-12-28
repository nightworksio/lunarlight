//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::{Message, Whole};
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// The stream is one of events a server sends, in lines.
pub(crate) fn stream_line_too_long(limit: impl Into<Whole>) -> Message<'static> {
    let limit: Whole = limit.into();
    let english = if limit.get() == 1 {
        String::from("the stream has a line longer than 1 byte")
    } else {
        format!("the stream has a line longer than {limit} bytes")
    };
    Message::new("sse.stream.line_too_long", english)
        .public("limit", limit)
}

/// The stream is one of events a server sends.
pub(crate) fn stream_event_too_large(limit: impl Into<Whole>) -> Message<'static> {
    let limit: Whole = limit.into();
    let english = if limit.get() == 1 {
        String::from("the stream has an event larger than 1 byte")
    } else {
        format!("the stream has an event larger than {limit} bytes")
    };
    Message::new("sse.stream.event_too_large", english)
        .public("limit", limit)
}

/// The stream is one of events a server sends, and what is held of it is what waits for the end of an event.
pub(crate) fn stream_held_too_much(limit: impl Into<Whole>) -> Message<'static> {
    let limit: Whole = limit.into();
    let english = if limit.get() == 1 {
        String::from("the stream asks to hold more than 1 byte")
    } else {
        format!("the stream asks to hold more than {limit} bytes")
    };
    Message::new("sse.stream.held_too_much", english)
        .public("limit", limit)
}

/// The id is that of an event, by which a page says where in the stream it was.
pub(crate) const fn frame_id_breaks_line() -> Message<'static> {
    Message::plain("sse.frame.id_breaks_line", "the id holds a line break")
}

/// The id is that of an event. NUL is the name of a character that shows as nothing.
pub(crate) const fn frame_id_holds_null() -> Message<'static> {
    Message::plain("sse.frame.id_holds_null", "the id holds NUL")
}

/// The id is that of the last event a program read, which it sends in a header, a line at the head of a request, to be sent those after it.
pub(crate) const fn frame_id_unsendable() -> Message<'static> {
    Message::plain("sse.frame.id_unsendable", "the id cannot be sent back in a header")
}

/// The name is that of an event, which says what kind of one it is.
pub(crate) const fn frame_name_breaks_line() -> Message<'static> {
    Message::plain("sse.frame.name_breaks_line", "the event name holds a line break")
}

/// The retry is how long a page is asked to wait before it comes back.
pub(crate) const fn frame_retry_too_long() -> Message<'static> {
    Message::plain("sse.frame.retry_too_long", "the retry is longer than a reader takes")
}

/// The stream is one of events a server sends.
#[cfg(feature = "problem")]
pub(crate) const fn explained_larger_what() -> Sentence<'static> {
    Sentence::plain("sse.explained.larger.what", "The event stream is larger in one place than this application reads.")
}

/// The stream is one of events a server sends.
#[cfg(feature = "problem")]
pub(crate) const fn explained_larger_todo() -> Sentence<'static> {
    Sentence::plain("sse.explained.larger.todo", "Check that the address serves the stream you meant, or raise the limit.")
}

/// The stream is one of events a server sends.
#[cfg(feature = "problem")]
pub(crate) const fn explained_stopped() -> Sentence<'static> {
    Sentence::plain("sse.explained.stopped", "The events before that place were read, and nothing after it.")
}

/// The event is one to be sent in a stream.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unwritten_what() -> Sentence<'static> {
    Sentence::plain("sse.explained.unwritten.what", "The event cannot be written.")
}

/// The event is one to be sent in a stream.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unsent() -> Sentence<'static> {
    Sentence::plain("sse.explained.unsent", "Nothing of the event was written.")
}

/// The id is that of an event. NUL is the name of a character that shows as nothing.
#[cfg(feature = "problem")]
pub(crate) const fn explained_id_todo() -> Sentence<'static> {
    Sentence::plain("sse.explained.id.todo", "Give the event an id without a line break or NUL.")
}

/// The id is that of the last event a program read.
#[cfg(feature = "problem")]
pub(crate) const fn explained_resume_what() -> Sentence<'static> {
    Sentence::plain("sse.explained.resume.what", "The stream cannot be resumed from the id kept.")
}

/// The server is the one that sends the stream.
#[cfg(feature = "problem")]
pub(crate) const fn explained_resume_means() -> Sentence<'static> {
    Sentence::plain("sse.explained.resume.means", "Nothing was asked of the server.")
}

/// ASCII is the set of plain characters.
#[cfg(feature = "problem")]
pub(crate) const fn explained_resume_todo() -> Sentence<'static> {
    Sentence::plain("sse.explained.resume.todo", "Resume from an id of printable ASCII, with no space at either end.")
}

/// The name says what kind of event it is.
#[cfg(feature = "problem")]
pub(crate) const fn explained_name_todo() -> Sentence<'static> {
    Sentence::plain("sse.explained.name.todo", "Give the event a name without a line break.")
}

/// The client is the page or the program the stream is sent to.
#[cfg(feature = "problem")]
pub(crate) const fn explained_retry_todo() -> Sentence<'static> {
    Sentence::plain("sse.explained.retry.todo", "Ask for a shorter wait before the client reconnects.")
}
