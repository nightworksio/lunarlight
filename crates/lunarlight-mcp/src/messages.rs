//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::{Message, Name, Says};
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// The name is of a tool, a resource or a prompt the server offers.
pub(crate) const fn reason_bad_name() -> Message<'static> {
    Message::plain("mcp.reason.bad_name", "a name or a URI is empty, too long, or holds a control character")
}

/// The name is of a tool, a resource or a prompt the server offers.
pub(crate) const fn reason_duplicate() -> Message<'static> {
    Message::plain("mcp.reason.duplicate", "a name or a URI is given twice")
}

/// The entries are the tools, the resources and the prompts a server offers.
pub(crate) const fn reason_too_many() -> Message<'static> {
    Message::plain("mcp.reason.too_many", "there are more entries than the limits take")
}

/// A schema says what a tool takes or gives, and JSON Schema is the name of the way it is written.
pub(crate) const fn reason_bad_schema() -> Message<'static> {
    Message::plain("mcp.reason.bad_schema", "the schema is not a JSON Schema object this server reads")
}

/// A ticket is what the program names a request by that it still has to answer.
pub(crate) const fn reason_unasked() -> Message<'static> {
    Message::plain("mcp.reason.unasked", "the ticket names no request the session holds")
}

/// The outcome is what the program answers a request with.
pub(crate) const fn reason_mismatched() -> Message<'static> {
    Message::plain("mcp.reason.mismatched", "the outcome is of another kind than what was asked")
}

/// A tool is something the program does when an assistant asks.
pub(crate) const fn reason_bad_structured() -> Message<'static> {
    Message::plain("mcp.reason.bad_structured", "what the tool gave is not a JSON object within the limits")
}

/// A tool is something the program does when an assistant asks, and its output schema says what it promises to give.
pub(crate) const fn reason_off_schema() -> Message<'static> {
    Message::plain("mcp.reason.off_schema", "what the tool gave does not meet its output schema")
}

/// The outcome is what the program answers a request with. The revision is the version of the protocol the two sides speak.
pub(crate) const fn reason_unsupported() -> Message<'static> {
    Message::plain("mcp.reason.unsupported", "the outcome holds what the session's revision has no form for")
}

/// The progress is a number that says how far a request is.
pub(crate) const fn reason_bad_progress() -> Message<'static> {
    Message::plain("mcp.reason.bad_progress", "the progress is no finite number above the one before it")
}

/// The message is one between a client and the server.
pub(crate) const fn reason_too_large() -> Message<'static> {
    Message::plain("mcp.reason.too_large", "the message is longer than the limits take")
}

/// The line is one a client wrote. UTF-8 is the name of an encoding of text and stays as it is.
pub(crate) const fn reason_not_utf8() -> Message<'static> {
    Message::plain("mcp.reason.not_utf8", "the line is not UTF-8")
}

/// The message is one the server writes, on a line of its own.
pub(crate) const fn reason_embedded_newline() -> Message<'static> {
    Message::plain("mcp.reason.embedded_newline", "the message holds a line end")
}

/// Origin is the name of a header, which says what page a request came from, and stays as it is. The gate is the list of those that may.
pub(crate) const fn reason_origin() -> Message<'static> {
    Message::plain("mcp.reason.origin", "the request's Origin is not one the gate allows")
}

/// The endpoint is the address of the server, and the method what a request asks to do, such as GET or POST.
pub(crate) const fn reason_method() -> Message<'static> {
    Message::plain("mcp.reason.method", "the endpoint does not take the request's method")
}

/// The endpoint is the address of the server. A request says which kinds of answer it takes.
pub(crate) const fn reason_not_acceptable() -> Message<'static> {
    Message::plain("mcp.reason.not_acceptable", "the request does not accept what the endpoint answers with")
}

/// A revision is a version of the protocol the two sides speak.
pub(crate) const fn reason_bad_version() -> Message<'static> {
    Message::plain("mcp.reason.bad_version", "the request names a revision of the protocol that is not spoken")
}

/// A session is what a client begins with the server, and names in each request.
pub(crate) const fn reason_bad_session() -> Message<'static> {
    Message::plain("mcp.reason.bad_session", "the request's session id is not written as one")
}

/// A session is what a client begins with the server, and names in each request.
pub(crate) const fn reason_no_session() -> Message<'static> {
    Message::plain("mcp.reason.no_session", "the request names no session")
}

/// A session is what a client begins with the server, and names in each request.
pub(crate) const fn reason_unknown_session() -> Message<'static> {
    Message::plain("mcp.reason.unknown_session", "the request names a session that is not held")
}

/// A stream is what a client is sent events in, each with an id of its own.
pub(crate) const fn reason_bad_event_id() -> Message<'static> {
    Message::plain("mcp.reason.bad_event_id", "the event id is none of the stream's")
}

/// A stream is what a client is sent events in, each with an id of its own.
pub(crate) const fn reason_forgotten() -> Message<'static> {
    Message::plain("mcp.reason.forgotten", "the events after the event id are kept no more")
}

/// A stream is what a client is sent events in. Its state is what the program keeps of it, as a text.
pub(crate) const fn reason_bad_state() -> Message<'static> {
    Message::plain("mcp.reason.bad_state", "the state is not what a stream writes")
}

/// A stream is what a client is sent events in. The wait is how long the client is asked to wait before it comes back.
pub(crate) const fn reason_bad_retry() -> Message<'static> {
    Message::plain("mcp.reason.bad_retry", "the wait is longer than a stream can say")
}

/// The host is the machine or the platform the program runs on.
pub(crate) const fn reason_unrandom() -> Message<'static> {
    Message::plain("mcp.reason.unrandom", "the host gave no random bytes")
}

/// What is one of the messages under `reason`. The detail is one word, as a schema is written with: the name of a rule that is not met, such as required.
pub(crate) fn part_detail(what: &dyn Says, detail: Name) -> Message<'_> {
    let english = format!("{what}: {detail}");
    Message::new("mcp.part.detail", english)
        .public("what", what.said())
        .public("detail", detail)
}

/// A tool is something the program does when an assistant asks, and its name the program's own.
#[cfg(feature = "typed")]
pub(crate) fn typed_name(tool: &str) -> Message<'_> {
    let english = format!("the tool `{tool}` is not listed: its name is not one a tool has");
    Message::new("mcp.typed.name", english)
        .public("tool", tool)
}

/// A tool is something the program does when an assistant asks. A schema says what values something may be.
#[cfg(feature = "typed")]
pub(crate) fn typed_schema(tool: &str) -> Message<'_> {
    let english = format!("the tool `{tool}` is not listed: a type of it has no schema of an object");
    Message::new("mcp.typed.schema", english)
        .public("tool", tool)
}

/// A tool is something the program does when an assistant asks, and the server what lists it.
#[cfg(feature = "typed")]
pub(crate) fn typed_unlisted(tool: &str) -> Message<'_> {
    let english = format!("the tool `{tool}` is not listed: the server does not take it");
    Message::new("mcp.typed.unlisted", english)
        .public("tool", tool)
}

/// What is one of the messages above under `typed`. The reason is a message of its own.
#[cfg(feature = "typed")]
pub(crate) fn typed_because<'m>(what: &'m dyn Says, reason: &'m dyn Says) -> Message<'m> {
    let english = format!("{what}: {reason}");
    Message::new("mcp.typed.because", english)
        .public("what", what.said())
        .public("reason", reason.said())
}

/// The server is the program that offers tools to an assistant.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unbuilt() -> Sentence<'static> {
    Sentence::plain("mcp.explained.unbuilt", "The server is not built, so it answers nothing.")
}

/// A session is what a client begins with the server.
#[cfg(feature = "problem")]
pub(crate) const fn explained_untaken() -> Sentence<'static> {
    Sentence::plain("mcp.explained.untaken", "The session is as it was, and the request is still to be answered.")
}

/// The line is one a client wrote or one to write to it.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unread() -> Sentence<'static> {
    Sentence::plain("mcp.explained.unread", "Nothing of the line was handed on, and the lines after it are read.")
}

/// A session is what a client begins with the server. The status is the number a request is answered with.
#[cfg(feature = "problem")]
pub(crate) const fn explained_refused() -> Sentence<'static> {
    Sentence::plain("mcp.explained.refused", "The request reached no session, and is answered with the status alone.")
}

/// A stream is what a client is sent events in.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unstreamed() -> Sentence<'static> {
    Sentence::plain("mcp.explained.unstreamed", "The stream is as it was, and nothing was written for it.")
}

/// A server offers an assistant tools it calls, resources it reads and prompts it is asked by.
#[cfg(feature = "problem")]
pub(crate) const fn explained_entry_what() -> Sentence<'static> {
    Sentence::plain("mcp.explained.entry.what", "A tool, a resource or a prompt cannot be listed as it is named.")
}

/// It is said of the tools, the resources and the prompts a server offers.
#[cfg(feature = "problem")]
pub(crate) const fn explained_entry_todo() -> Sentence<'static> {
    Sentence::plain("mcp.explained.entry.todo", "Give each a name of its own within the server's limits.")
}

/// A schema says what a tool takes or gives.
#[cfg(feature = "problem")]
pub(crate) const fn explained_schema_what() -> Sentence<'static> {
    Sentence::plain("mcp.explained.schema.what", "A tool's schema is not one the server reads.")
}

/// JSON Schema is the name of the way a schema is written, 2020-12 a version of it, and a keyword the name of a rule in one. `schema` is a program library.
#[cfg(feature = "problem")]
pub(crate) const fn explained_schema_todo() -> Sentence<'static> {
    Sentence::plain("mcp.explained.schema.todo", "Give a JSON Schema object of draft 2020-12 with the keywords `schema` takes.")
}

/// The answer is the program's own, to a request of a client.
#[cfg(feature = "problem")]
pub(crate) const fn explained_answer_what() -> Sentence<'static> {
    Sentence::plain("mcp.explained.answer.what", "An answer does not fit what the session asked.")
}

/// The outcome is what the program answers a request with.
#[cfg(feature = "problem")]
pub(crate) const fn explained_answer_todo() -> Sentence<'static> {
    Sentence::plain("mcp.explained.answer.todo", "Answer each question once, with the kind of outcome it asks for.")
}

/// A tool is something the program does when an assistant asks, and its output schema says what it promises to give.
#[cfg(feature = "problem")]
pub(crate) const fn explained_given_what() -> Sentence<'static> {
    Sentence::plain("mcp.explained.given.what", "What a tool gave is not what its output schema promises.")
}

/// The schema says what the tool promises to give.
#[cfg(feature = "problem")]
pub(crate) const fn explained_given_todo() -> Sentence<'static> {
    Sentence::plain("mcp.explained.given.todo", "Give a JSON object that meets the schema, or say that the tool failed.")
}

/// The progress is a number that says how far a request is.
#[cfg(feature = "problem")]
pub(crate) const fn explained_progress_what() -> Sentence<'static> {
    Sentence::plain("mcp.explained.progress.what", "A progress is not above the one before it.")
}

/// It is said of the number that says how far a request is.
#[cfg(feature = "problem")]
pub(crate) const fn explained_progress_todo() -> Sentence<'static> {
    Sentence::plain("mcp.explained.progress.todo", "Report a finite number that grows with each report.")
}

/// A client is what speaks to the server for an assistant.
#[cfg(feature = "problem")]
pub(crate) const fn explained_line_what() -> Sentence<'static> {
    Sentence::plain("mcp.explained.line.what", "A line a client wrote could not be read.")
}

/// A client is what speaks to the server for an assistant.
#[cfg(feature = "problem")]
pub(crate) const fn explained_line_todo() -> Sentence<'static> {
    Sentence::plain("mcp.explained.line.todo", "Raise the limit where the client's messages are this long.")
}

/// The message is one the server writes, on a line of its own.
#[cfg(feature = "problem")]
pub(crate) const fn explained_newline_what() -> Sentence<'static> {
    Sentence::plain("mcp.explained.newline.what", "A message to write holds a line end.")
}

/// Compact JSON has no space or line end between its parts.
#[cfg(feature = "problem")]
pub(crate) const fn explained_newline_todo() -> Sentence<'static> {
    Sentence::plain("mcp.explained.newline.todo", "Write each message as one line of compact JSON.")
}

/// The endpoint is the address of the server.
#[cfg(feature = "problem")]
pub(crate) const fn explained_origin_what() -> Sentence<'static> {
    Sentence::plain("mcp.explained.origin.what", "A request came from a page the endpoint does not serve.")
}

/// The origin is the address of the site a page is of, and the gate the list of those a request may come from.
#[cfg(feature = "problem")]
pub(crate) const fn explained_origin_todo() -> Sentence<'static> {
    Sentence::plain("mcp.explained.origin.todo", "Add the page's origin to the gate where it is the application's own.")
}

/// The endpoint is the address of the server.
#[cfg(feature = "problem")]
pub(crate) const fn explained_request_what() -> Sentence<'static> {
    Sentence::plain("mcp.explained.request.what", "A request is not one the endpoint takes.")
}

/// POST, GET and DELETE are the names of methods and stay as they are. The transport is the part of the protocol that says how a request is sent.
#[cfg(feature = "problem")]
pub(crate) const fn explained_request_todo() -> Sentence<'static> {
    Sentence::plain("mcp.explained.request.todo", "Send a POST, a GET or a DELETE as the protocol's transport writes it.")
}

/// The application is what keeps the sessions clients begin.
#[cfg(feature = "problem")]
pub(crate) const fn explained_session_what() -> Sentence<'static> {
    Sentence::plain("mcp.explained.session.what", "A request names no session the application holds.")
}

/// `initialize` is the name of the first request of a session.
#[cfg(feature = "problem")]
pub(crate) const fn explained_session_todo() -> Sentence<'static> {
    Sentence::plain("mcp.explained.session.todo", "Begin a session with an initialize request that carries no session id.")
}

/// A stream is what a client is sent events in, and can take up where it left off.
#[cfg(feature = "problem")]
pub(crate) const fn explained_stream_what() -> Sentence<'static> {
    Sentence::plain("mcp.explained.stream.what", "A stream cannot be taken up as asked.")
}

/// A stream is what a client is sent events in, each with an id of its own.
#[cfg(feature = "problem")]
pub(crate) const fn explained_stream_todo() -> Sentence<'static> {
    Sentence::plain("mcp.explained.stream.todo", "Resume from an event id the stream gave and still keeps.")
}

/// The host is the machine or the platform the program runs on, and an id what names a session.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unrandom_what() -> Sentence<'static> {
    Sentence::plain("mcp.explained.unrandom.what", "The host had no random bytes for a session's id.")
}

/// An id is what names a session, and whoever has it speaks for it.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unrandom_means() -> Sentence<'static> {
    Sentence::plain("mcp.explained.unrandom.means", "No session was begun, and no guessable id was made in its place.")
}

/// The host is the machine or the platform the program runs on.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unrandom_todo() -> Sentence<'static> {
    Sentence::plain("mcp.explained.unrandom.todo", "Check the host's source of randomness.")
}

/// A tool is something the application does when an assistant asks.
#[cfg(all(feature = "problem", feature = "typed"))]
pub(crate) const fn explained_typed_unlisted_what() -> Sentence<'static> {
    Sentence::plain("mcp.explained.typed.unlisted.what", "A tool of the application is not listed.")
}

/// It is said where a tool of the application could not be listed.
#[cfg(all(feature = "problem", feature = "typed"))]
pub(crate) const fn explained_typed_unlisted_means() -> Sentence<'static> {
    Sentence::plain("mcp.explained.typed.unlisted.means", "The application does not start.")
}

/// ASCII is the set of plain characters.
#[cfg(all(feature = "problem", feature = "typed"))]
pub(crate) const fn explained_typed_unlisted_name() -> Sentence<'static> {
    Sentence::plain("mcp.explained.typed.unlisted.name", "Name it with ASCII letters, digits, `_`, `-` and `.`, 128 of them at most.")
}

/// A schema says what values something may be. The detail is a sentence beside this one.
#[cfg(all(feature = "problem", feature = "typed"))]
pub(crate) const fn explained_typed_unlisted_schema() -> Sentence<'static> {
    Sentence::plain("mcp.explained.typed.unlisted.schema", "Mend the schema the detail names.")
}

/// The server is the part of the application that lists its tools.
#[cfg(all(feature = "problem", feature = "typed"))]
pub(crate) const fn explained_typed_unlisted_once() -> Sentence<'static> {
    Sentence::plain("mcp.explained.typed.unlisted.once", "Name each tool once, or raise the server's limits.")
}

/// A tool is something the application does when an assistant asks.
#[cfg(all(feature = "problem", feature = "typed"))]
pub(crate) const fn explained_typed_failed_what() -> Sentence<'static> {
    Sentence::plain("mcp.explained.typed.failed.what", "A tool of the application failed.")
}

/// It is said of a tool, something the application does when an assistant asks.
#[cfg(all(feature = "problem", feature = "typed"))]
pub(crate) const fn explained_typed_failed_means() -> Sentence<'static> {
    Sentence::plain("mcp.explained.typed.failed.means", "What it was called for was not done.")
}

/// It is a tool, and the detail a sentence beside this one.
#[cfg(all(feature = "problem", feature = "typed"))]
pub(crate) const fn explained_typed_failed_shown() -> Sentence<'static> {
    Sentence::plain("mcp.explained.typed.failed.shown", "Call it again as the detail says.")
}

/// The caller is the assistant a tool failed for, and the detail a sentence beside this one.
#[cfg(all(feature = "problem", feature = "typed"))]
pub(crate) const fn explained_typed_failed_hidden() -> Sentence<'static> {
    Sentence::plain("mcp.explained.typed.failed.hidden", "Mend what the detail names; the caller was told only that it failed.")
}
