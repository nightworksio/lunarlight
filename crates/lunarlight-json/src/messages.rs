//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-catalog`, and never by hand: a test fails
//! where the two differ.

use lunarlight_said::{Message, Says, Sentence, Whole};

/// The text is one that was sent as JSON. JSON is the name of a format and stays as it is.
pub(crate) const fn kind_end() -> Sentence<'static> {
    Sentence::plain("json.kind.end", "the text ends before the value does")
}

/// The text is one that was sent as JSON. JSON is the name of a format and stays as it is.
pub(crate) const fn kind_unexpected() -> Sentence<'static> {
    Sentence::plain("json.kind.unexpected", "a character stands where JSON allows none")
}

/// The text is one that was sent as JSON. JSON is the name of a format and stays as it is.
pub(crate) const fn kind_number() -> Sentence<'static> {
    Sentence::plain("json.kind.number", "a number is not written as JSON writes one")
}

/// The text is one that was sent as JSON. JSON is the name of a format and stays as it is.
pub(crate) const fn kind_escape() -> Sentence<'static> {
    Sentence::plain("json.kind.escape", "a string holds a backslash that starts no escape")
}

/// The text is one that was sent as JSON. JSON is the name of a format and stays as it is.
pub(crate) const fn kind_surrogate() -> Sentence<'static> {
    Sentence::plain("json.kind.surrogate", "an escape names half of a character")
}

/// The text is one that was sent as JSON. JSON is the name of a format and stays as it is.
pub(crate) const fn kind_control() -> Sentence<'static> {
    Sentence::plain("json.kind.control", "a string holds a control character unescaped")
}

/// The text is one that was sent as JSON. JSON is the name of a format and stays as it is.
pub(crate) const fn kind_trailing() -> Sentence<'static> {
    Sentence::plain("json.kind.trailing", "something follows the value")
}

/// The text is one that was sent as JSON. JSON is the name of a format and stays as it is.
pub(crate) fn kind_too_large(limit: impl Into<Whole>) -> Sentence<'static> {
    let limit: Whole = limit.into();
    let english = if limit.get() == 1 {
        String::from("the text is longer than 1 byte")
    } else {
        format!("the text is longer than {limit} bytes")
    };
    Sentence::new("json.kind.too_large", english)
        .public("limit", limit)
}

/// The text is one that was sent as JSON. JSON is the name of a format and stays as it is.
pub(crate) fn kind_too_deep(limit: impl Into<Whole>) -> Sentence<'static> {
    let limit: Whole = limit.into();
    let english = format!("the text nests deeper than {limit}");
    Sentence::new("json.kind.too_deep", english)
        .public("limit", limit)
}

/// An indent is the space before a line of JSON, once for each level the line is nested in. JSON is the name of a format and stays as it is.
pub(crate) fn kind_too_wide(limit: impl Into<Whole>) -> Sentence<'static> {
    let limit: Whole = limit.into();
    let english = format!("an indent is wider than {limit} spaces");
    Sentence::new("json.kind.too_wide", english)
        .public("limit", limit)
}

/// The text is one that was sent as JSON. JSON is the name of a format and stays as it is.
pub(crate) const fn kind_no_path() -> Sentence<'static> {
    Sentence::plain("json.kind.no_path", "the path names no value")
}

/// The text is one that was sent as JSON. JSON is the name of a format and stays as it is.
pub(crate) const fn kind_mismatch() -> Sentence<'static> {
    Sentence::plain("json.kind.mismatch", "the path steps into a value of another kind")
}

/// The text is one that was sent as JSON. JSON is the name of a format and stays as it is.
pub(crate) const fn kind_key_exists() -> Sentence<'static> {
    Sentence::plain("json.kind.key_exists", "the object has that key already")
}

/// The text is one that was sent as JSON. JSON is the name of a format and stays as it is.
pub(crate) const fn kind_duplicate_key() -> Sentence<'static> {
    Sentence::plain("json.kind.duplicate_key", "the object has that key more than once")
}

/// The text is one that was sent as JSON. JSON is the name of a format and stays as it is.
pub(crate) const fn kind_spelling() -> Sentence<'static> {
    Sentence::plain("json.kind.spelling", "the new value is not spelled as JSON spells one")
}

/// The text is one that was sent as JSON. JSON is the name of a format and stays as it is.
pub(crate) const fn kind_range() -> Sentence<'static> {
    Sentence::plain("json.kind.range", "a replacement does not fit the text")
}

/// The text is one that was sent as JSON. JSON is the name of a format and stays as it is.
pub(crate) const fn kind_repeated() -> Sentence<'static> {
    Sentence::plain("json.kind.repeated", "an object has a key more than once")
}

/// The text is one that was sent as JSON. JSON is the name of a format and stays as it is.
pub(crate) const fn kind_overflow() -> Sentence<'static> {
    Sentence::plain("json.kind.overflow", "a number is past the largest double")
}

/// The text is one that was sent as JSON. JSON is the name of a format and stays as it is.
pub(crate) const fn kind_inexact() -> Sentence<'static> {
    Sentence::plain("json.kind.inexact", "an integer reads as a double written otherwise")
}

/// The text is one that was sent as JSON. JSON is the name of a format and stays as it is.
pub(crate) const fn kind_not_an_object() -> Sentence<'static> {
    Sentence::plain("json.kind.not_an_object", "the value is no object")
}

/// JSON Pointer is the name of a way to write the path to a value in JSON, and the pointer is one.
pub(crate) const fn pointer_too_long() -> Sentence<'static> {
    Sentence::plain("json.pointer.too_long", "the pointer is longer than is read")
}

/// JSON Pointer is the name of a way to write the path to a value in JSON, and the pointer is one.
pub(crate) const fn pointer_too_deep() -> Sentence<'static> {
    Sentence::plain("json.pointer.too_deep", "the pointer is deeper than is read")
}

/// JSON Pointer is the name of a way to write the path to a value in JSON, and the pointer is one. The sign between accents stays as it is.
pub(crate) const fn pointer_rooted() -> Sentence<'static> {
    Sentence::plain("json.pointer.rooted", "a pointer is empty or starts with `/`")
}

/// JSON Pointer is the name of a way to write the path to a value in JSON, and the pointer is one. A token is a part of it, and the signs between accents stay as they are.
pub(crate) const fn pointer_escape() -> Sentence<'static> {
    Sentence::plain("json.pointer.escape", "a `~` in a pointer is written `~0`, and a `/` in a token `~1`")
}

/// The envelope is the outer part of a message in JSON-RPC, a way to call a program.
pub(crate) const fn envelope_not_an_object() -> Sentence<'static> {
    Sentence::plain("json.envelope.not_an_object", "it is not an object")
}

/// The envelope is the outer part of a message in JSON-RPC, a way to call a program. A key names a value in it.
pub(crate) const fn envelope_repeated() -> Sentence<'static> {
    Sentence::plain("json.envelope.repeated", "it has a key twice")
}

/// The envelope is the outer part of a message in JSON-RPC, a way to call a program.
pub(crate) const fn envelope_version() -> Sentence<'static> {
    Sentence::plain("json.envelope.version", "its version is not 2.0")
}

/// The envelope is the outer part of a message in JSON-RPC, a way to call a program. The method is the name of what is called.
pub(crate) const fn envelope_method() -> Sentence<'static> {
    Sentence::plain("json.envelope.method", "it names no method")
}

/// The envelope is the outer part of a message in JSON-RPC, a way to call a program. The parameters are what a call is given, and an array is a list.
pub(crate) const fn envelope_params() -> Sentence<'static> {
    Sentence::plain("json.envelope.params", "its parameters are not an array or an object")
}

/// The envelope is the outer part of a message in JSON-RPC, a way to call a program. The id tells which request an answer is of, a string is a text between quotes, and null stays as it is.
pub(crate) const fn envelope_id() -> Sentence<'static> {
    Sentence::plain("json.envelope.id", "its id is not a string, a number or null")
}

/// The envelope is the outer part of a message in JSON-RPC, a way to call a program. An answer holds what a call came to, or why it failed.
pub(crate) const fn envelope_outcome() -> Sentence<'static> {
    Sentence::plain("json.envelope.outcome", "it is not a result or an error alone")
}

/// The envelope is the outer part of a message in JSON-RPC, a way to call a program. The error is the part of an answer that says why a call failed.
pub(crate) const fn envelope_error() -> Sentence<'static> {
    Sentence::plain("json.envelope.error", "its error is not an object with a code and a message")
}

/// The envelope is the outer part of a message in JSON-RPC, a way to call a program. A batch is several envelopes sent as one.
pub(crate) const fn envelope_empty() -> Sentence<'static> {
    Sentence::plain("json.envelope.empty", "it is a batch of nothing")
}

/// What is wrong is one of the messages under `pointer`. The bytes are those of the pointer, counted from 0.
pub(crate) fn placed_pointer(fault: &dyn Says, at: impl Into<Whole>) -> Message<'_> {
    let at: Whole = at.into();
    let english = format!("{fault}, at byte {at}");
    Message::new("json.placed.pointer", english)
        .public("fault", fault.said())
        .public("at", at)
}

/// The flaw is one of the messages under `envelope`. JSON-RPC is the name of a way to call a program and stays as it is. The bytes are those of the text, counted from 0.
pub(crate) fn placed_envelope(flaw: &dyn Says, at: impl Into<Whole>) -> Message<'_> {
    let at: Whole = at.into();
    let english = format!("the envelope is no JSON-RPC one: {flaw}, at byte {at}");
    Message::new("json.placed.envelope", english)
        .public("flaw", flaw.said())
        .public("at", at)
}

/// JSON is the name of a format and stays as it is. The line and the column are where the reading stopped.
#[cfg(feature = "serde")]
pub(crate) fn placed_unfit(line: impl Into<Whole>, column: impl Into<Whole>) -> Message<'static> {
    let line: Whole = line.into();
    let column: Whole = column.into();
    let english = format!("line {line}, column {column}: the JSON is not what is read");
    Message::new("json.placed.unfit", english)
        .public("line", line)
        .public("column", column)
}

/// JSON is the name of a format and stays as it is.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unread_what() -> Sentence<'static> {
    Sentence::plain("json.explained.unread.what", "The JSON cannot be read.")
}

/// JSON is the name of a format and stays as it is.
#[cfg(feature = "problem")]
pub(crate) const fn explained_larger_what() -> Sentence<'static> {
    Sentence::plain("json.explained.larger.what", "The JSON is larger than this application takes.")
}

/// JSON is the name of a format and stays as it is.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unchanged_what() -> Sentence<'static> {
    Sentence::plain("json.explained.unchanged.what", "The JSON cannot be changed.")
}

/// A key names a value in an object, and an index is the place of a value in a list.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unchanged_todo_path() -> Sentence<'static> {
    Sentence::plain("json.explained.unchanged.todo.path", "Name a value the file has, by every key and index that leads to it.")
}

/// A key names a value in an object of the JSON.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unchanged_todo_key_exists() -> Sentence<'static> {
    Sentence::plain("json.explained.unchanged.todo.key_exists", "Choose a key the object does not have, or change the value it has.")
}

/// An object of the JSON has the same key more than once.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unchanged_todo_duplicate_key() -> Sentence<'static> {
    Sentence::plain("json.explained.unchanged.todo.duplicate_key", "Take out the other members with that key first.")
}

/// JSON is the name of a format and stays as it is. So do the three numbers.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unchanged_todo_spelling() -> Sentence<'static> {
    Sentence::plain("json.explained.unchanged.todo.spelling", "Spell the number as JSON does, such as 12, -0.5 or 6.02e23, and give a raw value as one JSON value with nothing around it.")
}

/// The edits are changes of a text, each at a place in it.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unchanged_todo_range() -> Sentence<'static> {
    Sentence::plain("json.explained.unchanged.todo.range", "Apply the edits to the text they were planned on.")
}

/// An indent is the space before a line of JSON, once for each level the line is nested in. A tab is one character.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unchanged_todo_too_wide() -> Sentence<'static> {
    Sentence::plain("json.explained.unchanged.todo.too_wide", "Indent each level by 16 spaces or fewer, or by a tab.")
}

/// An object of JSON is values, each under a key. JSON is the name of a format and stays as it is.
#[cfg(feature = "problem")]
pub(crate) const fn explained_repeated_what() -> Sentence<'static> {
    Sentence::plain("json.explained.repeated.what", "An object in the JSON has a key more than once.")
}

/// To hash or to sign the JSON is to make a short text of it that no other JSON has.
#[cfg(feature = "problem")]
pub(crate) const fn explained_repeated_means() -> Sentence<'static> {
    Sentence::plain("json.explained.repeated.means", "Nothing was read, hashed or signed from it.")
}

/// An object of JSON is values, each under a key.
#[cfg(feature = "problem")]
pub(crate) const fn explained_repeated_todo() -> Sentence<'static> {
    Sentence::plain("json.explained.repeated.todo", "Give each member of an object a key of its own.")
}

/// JSON is the name of a format and stays as it is.
#[cfg(feature = "problem")]
pub(crate) const fn explained_not_an_object_what() -> Sentence<'static> {
    Sentence::plain("json.explained.not_an_object.what", "The JSON is not an object.")
}

/// JSON is the name of a format and stays as it is.
#[cfg(feature = "problem")]
pub(crate) const fn explained_not_an_object_todo() -> Sentence<'static> {
    Sentence::plain("json.explained.not_an_object.todo", "Send one JSON object, whose members are named.")
}

/// The canonical form is the one way to write the JSON that everybody writes it in. JSON is the name of a format and stays as it is.
#[cfg(feature = "problem")]
pub(crate) const fn explained_uncanonical_what() -> Sentence<'static> {
    Sentence::plain("json.explained.uncanonical.what", "The JSON has no canonical form.")
}

/// To hash or to sign the JSON is to make a short text of it that no other JSON has.
#[cfg(feature = "problem")]
pub(crate) const fn explained_uncanonical_means() -> Sentence<'static> {
    Sentence::plain("json.explained.uncanonical.means", "Nothing was hashed or signed.")
}

/// A string is a text between quotes.
#[cfg(feature = "problem")]
pub(crate) const fn explained_uncanonical_todo() -> Sentence<'static> {
    Sentence::plain("json.explained.uncanonical.todo", "Write the number as a string, which is kept as it is written.")
}

/// JSON Pointer is the name of a way to write the path to a value in JSON and stays as it is.
#[cfg(feature = "problem")]
pub(crate) const fn explained_pointer_larger_what() -> Sentence<'static> {
    Sentence::plain("json.explained.pointer.larger.what", "The JSON Pointer is larger than this application takes.")
}

/// The root is the outermost value of the document, and the limits are what the program sets on how much it reads.
#[cfg(feature = "problem")]
pub(crate) const fn explained_pointer_larger_todo() -> Sentence<'static> {
    Sentence::plain("json.explained.pointer.larger.todo", "Name a value nearer the document's root, or raise the limits.")
}

/// JSON Pointer is the name of a way to write the path to a value in JSON and stays as it is.
#[cfg(feature = "problem")]
pub(crate) const fn explained_pointer_unread_what() -> Sentence<'static> {
    Sentence::plain("json.explained.pointer.unread.what", "The JSON Pointer could not be read.")
}

/// The signs between accents stay as they are. A key names a value in an object.
#[cfg(feature = "problem")]
pub(crate) const fn explained_pointer_unread_todo() -> Sentence<'static> {
    Sentence::plain("json.explained.pointer.unread.todo", "Write it from `/`, with a `~` in a key as `~0` and a `/` as `~1`.")
}

/// It is a path to a value in a document.
#[cfg(feature = "problem")]
pub(crate) const fn explained_pointer_means() -> Sentence<'static> {
    Sentence::plain("json.explained.pointer.means", "Nothing is found, read or changed by it.")
}

/// JSON-RPC is the name of a way to call a program with messages in JSON and stays as it is. The envelope is the outer part of one.
#[cfg(feature = "problem")]
pub(crate) const fn explained_envelope_what() -> Sentence<'static> {
    Sentence::plain("json.explained.envelope.what", "The JSON-RPC envelope cannot be read.")
}

/// It is a message that calls a program, or answers a call.
#[cfg(feature = "problem")]
pub(crate) const fn explained_envelope_means() -> Sentence<'static> {
    Sentence::plain("json.explained.envelope.means", "Nothing was called or answered by it.")
}

/// JSON is the name of a format and stays as it is.
#[cfg(feature = "problem")]
pub(crate) const fn explained_envelope_todo_not_an_object() -> Sentence<'static> {
    Sentence::plain("json.explained.envelope.todo.not_an_object", "Send each request or answer as one JSON object.")
}

/// JSON-RPC is the name of a way to call a program with messages in JSON and stays as it is. The envelope is the outer part of one.
#[cfg(feature = "problem")]
pub(crate) const fn explained_envelope_todo_repeated() -> Sentence<'static> {
    Sentence::plain("json.explained.envelope.todo.repeated", "Give each member of the envelope a key of its own.")
}

/// JSON-RPC is the name of a way to call a program with messages in JSON and stays as it is. The envelope is the outer part of one. So does what stands in quotes.
#[cfg(feature = "problem")]
pub(crate) const fn explained_envelope_todo_version() -> Sentence<'static> {
    Sentence::plain("json.explained.envelope.todo.version", "Write the version as \"jsonrpc\": \"2.0\", or leave it out for an envelope of 1.0.")
}

/// The method is the name of what is called. A string is a text between quotes.
#[cfg(feature = "problem")]
pub(crate) const fn explained_envelope_todo_method() -> Sentence<'static> {
    Sentence::plain("json.explained.envelope.todo.method", "Name the method as a string.")
}

/// The parameters are what a call is given. An array is a list, and 1.0 and 2.0 are versions.
#[cfg(feature = "problem")]
pub(crate) const fn explained_envelope_todo_params() -> Sentence<'static> {
    Sentence::plain("json.explained.envelope.todo.params", "Give the parameters as an array, or in 2.0 as an object; a request of 1.0 gives them always.")
}

/// The id tells which request an answer is of. A string is a text between quotes, and null stays as it is.
#[cfg(feature = "problem")]
pub(crate) const fn explained_envelope_todo_id() -> Sentence<'static> {
    Sentence::plain("json.explained.envelope.todo.id", "Give the id as a string, a number or null.")
}

/// An answer says what a call came to, or why it failed.
#[cfg(feature = "problem")]
pub(crate) const fn explained_envelope_todo_outcome() -> Sentence<'static> {
    Sentence::plain("json.explained.envelope.todo.outcome", "Answer with a result or an error, and never both.")
}

/// The error is the part of an answer that says why a call failed.
#[cfg(feature = "problem")]
pub(crate) const fn explained_envelope_todo_error() -> Sentence<'static> {
    Sentence::plain("json.explained.envelope.todo.error", "Give the error as an object with an integer code and a string message.")
}

/// A batch is several envelopes sent as one.
#[cfg(feature = "problem")]
pub(crate) const fn explained_envelope_todo_empty() -> Sentence<'static> {
    Sentence::plain("json.explained.envelope.todo.empty", "Send a batch of one envelope or more.")
}

/// JSON is the name of a format and stays as it is.
#[cfg(all(feature = "problem", feature = "serde"))]
pub(crate) const fn explained_unfit_what() -> Sentence<'static> {
    Sentence::plain("json.explained.unfit.what", "The JSON is not what this application reads.")
}

/// The members are the values of an object, each under its name.
#[cfg(all(feature = "problem", feature = "serde"))]
pub(crate) const fn explained_unfit_todo() -> Sentence<'static> {
    Sentence::plain("json.explained.unfit.todo", "Send the members the application asks for, each of the kind it reads.")
}
