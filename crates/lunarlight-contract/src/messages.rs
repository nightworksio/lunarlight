//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-catalog`, and never by hand: a test fails
//! where the two differ.

use lunarlight_said::{Message, Says, Whole};
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// It is said of an API's contract: its operations, each a request an application answers, and the types they read and answer with.
pub(crate) const fn kind_unrouted() -> Message<'static> {
    Message::plain("contract.kind.unrouted", "the operation names no route of the application")
}

/// It is said of an API's contract: its operations, each a request an application answers, and the types they read and answer with.
pub(crate) const fn kind_repeated() -> Message<'static> {
    Message::plain("contract.kind.repeated", "the operation is in the contract already")
}

/// It is said of an API's contract: its operations, each a request an application answers, and the types they read and answer with.
pub(crate) const fn kind_name() -> Message<'static> {
    Message::plain("contract.kind.name", "the name is not one every client can write")
}

/// It is said of an API's contract: its operations, each a request an application answers, and the types they read and answer with.
pub(crate) const fn kind_template() -> Message<'static> {
    Message::plain("contract.kind.template", "the template is not a path template")
}

/// It is said of an API's contract: its operations, each a request an application answers, and the types they read and answer with.
pub(crate) const fn kind_status() -> Message<'static> {
    Message::plain("contract.kind.status", "the status is not one the operation can answer on")
}

/// It is said of an API's contract: its operations, each a request an application answers, and the types they read and answer with.
pub(crate) const fn kind_parameter() -> Message<'static> {
    Message::plain("contract.kind.parameter", "the parameter is named as another is, or as its route's is not")
}

/// It is said of an API's contract: its operations, each a request an application answers, and the types they read and answer with.
pub(crate) const fn kind_conflict() -> Message<'static> {
    Message::plain("contract.kind.conflict", "two of one name, types or refusals, are described otherwise")
}

/// It is said of an API's contract: its operations, each a request an application answers, and the types they read and answer with.
pub(crate) const fn kind_reference() -> Message<'static> {
    Message::plain("contract.kind.reference", "the reference names no type of the contract")
}

/// It is said of an API's contract: its operations, each a request an application answers, and the types they read and answer with.
pub(crate) const fn kind_schema() -> Message<'static> {
    Message::plain("contract.kind.schema", "the schema is not one that reads as types")
}

/// It is said of an API's contract: its operations, each a request an application answers, and the types they read and answer with.
pub(crate) const fn kind_shape() -> Message<'static> {
    Message::plain("contract.kind.shape", "the type of a body or an answer is not an object")
}

/// It is said of an API's contract: its operations, each a request an application answers, and the types they read and answer with.
pub(crate) const fn kind_unread() -> Message<'static> {
    Message::plain("contract.kind.unread", "the document is not one this contract writes")
}

/// It is said of an API's contract: its operations, each a request an application answers, and the types they read and answer with.
pub(crate) const fn kind_namespace() -> Message<'static> {
    Message::plain("contract.kind.namespace", "the namespace is not written as PHP writes one")
}

/// It is said of an API's contract: its operations, each a request an application answers, and the types they read and answer with.
pub(crate) const fn kind_body() -> Message<'static> {
    Message::plain("contract.kind.body", "the method or the status carries no body")
}

/// It is said of an API's contract: its operations, each a request an application answers, and the types they read and answer with.
pub(crate) const fn kind_collided() -> Message<'static> {
    Message::plain("contract.kind.collided", "two names are written alike")
}

/// The language is one a program is written in. The names are those of four, and stay as they are.
pub(crate) const fn kind_language() -> Message<'static> {
    Message::plain("contract.kind.language", "no client is written in the language")
}

/// It is said of an API's contract: its operations, each a request an application answers, and the types they read and answer with.
pub(crate) const fn kind_header() -> Message<'static> {
    Message::plain("contract.kind.header", "the header is not one a credential can be sent in")
}

/// It is said of an API's contract: its operations, each a request an application answers, and the types they read and answer with.
pub(crate) const fn kind_version() -> Message<'static> {
    Message::plain("contract.kind.version", "the document is of no version of OpenAPI that is read")
}

/// It is said of an API's contract: its operations, each a request an application answers, and the types they read and answer with.
pub(crate) const fn kind_too_large() -> Message<'static> {
    Message::plain("contract.kind.too_large", "the document holds more than is read")
}

/// It is said of an API's contract: its operations, each a request an application answers, and the types they read and answer with.
pub(crate) const fn kind_media() -> Message<'static> {
    Message::plain("contract.kind.media", "the content type is not one a file is answered with")
}

/// It is said of an API's contract: its operations, each a request an application answers, and the types they read and answer with.
pub(crate) const fn kind_format() -> Message<'static> {
    Message::plain("contract.kind.format", "the format is not one the contract knows")
}

/// It is said of an API's contract: its operations, each a request an application answers, and the types they read and answer with.
pub(crate) const fn kind_rule() -> Message<'static> {
    Message::plain("contract.kind.rule", "the kind of the rule is not a word of its own")
}

/// It is said of an API's contract: its operations, each a request an application answers, and the types they read and answer with.
pub(crate) const fn kind_retirement() -> Message<'static> {
    Message::plain("contract.kind.retirement", "the operation goes otherwise than its route says")
}

/// It is said of an API's contract: its operations, each a request an application answers, and the types they read and answer with.
pub(crate) const fn kind_idempotency_key() -> Message<'static> {
    Message::plain("contract.kind.idempotency_key", "the operation is asked with a key otherwise than its route")
}

/// It is said of an API's contract: its operations, each a request an application answers, and the types they read and answer with.
pub(crate) const fn kind_admitted_first() -> Message<'static> {
    Message::plain("contract.kind.admitted_first", "the refusal of whom the application admits first is not named, or it admits nobody")
}

/// It is said of a part of an `OpenAPI` document that the contract read from it leaves out or keeps as less.
pub(crate) const fn reason_unheld() -> Message<'static> {
    Message::plain("contract.reason.unheld", "a contract holds no such part")
}

/// It is said of a part of an `OpenAPI` document that the contract read from it leaves out or keeps as less.
pub(crate) const fn reason_operation() -> Message<'static> {
    Message::plain("contract.reason.operation", "the operation is not one a contract holds")
}

/// It is said of a part of an `OpenAPI` document that the contract read from it leaves out or keeps as less.
pub(crate) const fn reason_parameter() -> Message<'static> {
    Message::plain("contract.reason.parameter", "the parameter is of no path and no query")
}

/// It is said of a part of an `OpenAPI` document that the contract read from it leaves out or keeps as less.
pub(crate) const fn reason_parameter_schema() -> Message<'static> {
    Message::plain("contract.reason.parameter_schema", "the parameter is kept as text")
}

/// It is said of a part of an `OpenAPI` document that the contract read from it leaves out or keeps as less.
pub(crate) const fn reason_optional_body() -> Message<'static> {
    Message::plain("contract.reason.optional_body", "the body is kept as one every request sends")
}

/// It is said of a part of an `OpenAPI` document that the contract read from it leaves out or keeps as less.
pub(crate) const fn reason_media_type() -> Message<'static> {
    Message::plain("contract.reason.media_type", "the media type is not the one read")
}

/// It is said of a part of an `OpenAPI` document that the contract read from it leaves out or keeps as less.
pub(crate) const fn reason_sent_as_json() -> Message<'static> {
    Message::plain("contract.reason.sent_as_json", "the media type is sent and asked for as application/json")
}

/// It is said of a part of an `OpenAPI` document that the contract read from it leaves out or keeps as less.
pub(crate) const fn reason_response() -> Message<'static> {
    Message::plain("contract.reason.response", "the response names no problem by its code")
}

/// It is said of a part of an `OpenAPI` document that the contract read from it leaves out or keeps as less.
pub(crate) const fn reason_security() -> Message<'static> {
    Message::plain("contract.reason.security", "the security is not one credential of a contract")
}

/// It is said of a part of an `OpenAPI` document that the contract read from it leaves out or keeps as less.
pub(crate) const fn reason_reference() -> Message<'static> {
    Message::plain("contract.reason.reference", "the reference is not followed")
}

/// It is said of a part of an `OpenAPI` document that the contract read from it leaves out or keeps as less.
pub(crate) const fn reason_keyword() -> Message<'static> {
    Message::plain("contract.reason.keyword", "the keyword is none of JSON Schema 2020-12")
}

/// It is said of a part of an `OpenAPI` document that the contract read from it leaves out or keeps as less.
pub(crate) const fn reason_unsaid() -> Message<'static> {
    Message::plain("contract.reason.unsaid", "the version of OpenAPI has no word for it")
}

/// What is one of the messages under `kind` or `reason`. Where is a name, a route or a place in a document, which whoever wrote the document chose.
pub(crate) fn part_at<'m>(what: &'m dyn Says, where_: &'m str) -> Message<'m> {
    let english = format!("{what}: {where_}");
    Message::new("contract.part.at", english)
        .public("what", what.said())
        .private("where", where_)
}

/// A contract is what an API says it answers, and a client a program written by it.
pub(crate) fn breaking_places(places: impl Into<Whole>) -> Message<'static> {
    let places: Whole = places.into();
    let english = format!("the contract breaks a client in {places} places");
    Message::new("contract.breaking.places", english)
        .public("places", places)
}

/// What says that a contract breaks a client. Where is a route or a type of the contract, and the change the name of what changed, such as removed.
pub(crate) fn breaking_first<'m>(what: &'m dyn Says, where_: &'m str, change: &'m str) -> Message<'m> {
    let english = format!("{what}, the first at {where_} ({change})");
    Message::new("contract.breaking.first", english)
        .public("what", what.said())
        .private("where", where_)
        .public("change", change)
}

/// A client is a program this crate writes from a contract.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unwritten() -> Sentence<'static> {
    Sentence::plain("contract.explained.unwritten", "No client is written.")
}

/// It is said of an API's contract: its operations, each a request an application answers, and the types they read and answer with.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unread_what() -> Sentence<'static> {
    Sentence::plain("contract.explained.unread.what", "A contract could not be read back.")
}

/// It is said of an API's contract: its operations, each a request an application answers, and the types they read and answer with.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unread_means() -> Sentence<'static> {
    Sentence::plain("contract.explained.unread.means", "It is not compared, and no client is written from it.")
}

/// `OpenAPI` is the name of a format, and stays as it is.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unread_todo() -> Sentence<'static> {
    Sentence::plain("contract.explained.unread.todo", "Keep the contract released as the OpenAPI document this crate wrote of it.")
}

/// It is said of an API's contract: its operations, each a request an application answers, and the types they read and answer with.
#[cfg(feature = "problem")]
pub(crate) const fn explained_document_what() -> Sentence<'static> {
    Sentence::plain("contract.explained.document.what", "A document could not be read as a contract.")
}

/// It is said of an API's contract: its operations, each a request an application answers, and the types they read and answer with.
#[cfg(feature = "problem")]
pub(crate) const fn explained_document_means() -> Sentence<'static> {
    Sentence::plain("contract.explained.document.means", "No contract is read from it, and no client is written.")
}

/// `OpenAPI` is the name of a format, and stays as it is.
#[cfg(feature = "problem")]
pub(crate) const fn explained_document_todo() -> Sentence<'static> {
    Sentence::plain("contract.explained.document.todo", "Hand over an OpenAPI 3.2, 3.1 or 3.0 document within what the reader takes.")
}

/// A namespace is what the names of a PHP program begin with.
#[cfg(feature = "problem")]
pub(crate) const fn explained_namespace_what() -> Sentence<'static> {
    Sentence::plain("contract.explained.namespace.what", "A client's namespace is not one PHP writes.")
}

/// A namespace is what the names of a PHP program begin with.
#[cfg(feature = "problem")]
pub(crate) const fn explained_namespace_todo() -> Sentence<'static> {
    Sentence::plain("contract.explained.namespace.todo", "Name the namespace by segments each written as PHP names a class.")
}

/// It is said of an API's contract: its operations, each a request an application answers, and the types they read and answer with.
#[cfg(feature = "problem")]
pub(crate) const fn explained_collided_what() -> Sentence<'static> {
    Sentence::plain("contract.explained.collided.what", "Two names of a contract are written alike in a client.")
}

/// It is said of an API's contract: its operations, each a request an application answers, and the types they read and answer with.
#[cfg(feature = "problem")]
pub(crate) const fn explained_collided_todo() -> Sentence<'static> {
    Sentence::plain("contract.explained.collided.todo", "Rename one of each two in its type's schema, or ask the client to number them.")
}

/// The language is one a program is written in. The names are those of four, and stay as they are.
#[cfg(feature = "problem")]
pub(crate) const fn explained_language_what() -> Sentence<'static> {
    Sentence::plain("contract.explained.language.what", "A client is asked for in a language none is written in.")
}

/// The language is one a program is written in. The names are those of four, and stay as they are.
#[cfg(feature = "problem")]
pub(crate) const fn explained_language_todo() -> Sentence<'static> {
    Sentence::plain("contract.explained.language.todo", "Ask for a client in PHP, Python, Rust or TypeScript.")
}

/// A rule is what a body is held to beyond its type, named by a word.
#[cfg(feature = "problem")]
pub(crate) const fn explained_rule_what() -> Sentence<'static> {
    Sentence::plain("contract.explained.rule.what", "A rule of a route is not named as a client can match on.")
}

/// It is said of an API's contract: its operations, each a request an application answers, and the types they read and answer with.
#[cfg(feature = "problem")]
pub(crate) const fn explained_rule_means() -> Sentence<'static> {
    Sentence::plain("contract.explained.rule.means", "The route is not added, or not described.")
}

/// `snake_case` is words in lower case with `_` between them.
#[cfg(feature = "problem")]
pub(crate) const fn explained_rule_todo() -> Sentence<'static> {
    Sentence::plain("contract.explained.rule.todo", "Name the rule by a word in snake_case that is no keyword of a schema.")
}

/// It is said of an API's contract: its operations, each a request an application answers, and the types they read and answer with.
#[cfg(feature = "problem")]
pub(crate) const fn explained_operation_what() -> Sentence<'static> {
    Sentence::plain("contract.explained.operation.what", "An operation could not be taken into the contract.")
}

/// It is said of an API's contract: its operations, each a request an application answers, and the types they read and answer with.
#[cfg(feature = "problem")]
pub(crate) const fn explained_operation_means() -> Sentence<'static> {
    Sentence::plain("contract.explained.operation.means", "The application does not describe its routes as it was written to.")
}

/// It is said of an API's contract: its operations, each a request an application answers, and the types they read and answer with.
#[cfg(feature = "problem")]
pub(crate) const fn explained_operation_todo() -> Sentence<'static> {
    Sentence::plain("contract.explained.operation.todo", "Mend the operation, or the type it names, at the place the detail says.")
}

/// It is said of an API's contract: its operations, each a request an application answers, and the types they read and answer with.
#[cfg(feature = "problem")]
pub(crate) const fn explained_breaking_what() -> Sentence<'static> {
    Sentence::plain("contract.explained.breaking.what", "The contract breaks a client of the one released before it.")
}

/// It is said of an API's contract: its operations, each a request an application answers, and the types they read and answer with.
#[cfg(feature = "problem")]
pub(crate) const fn explained_breaking_means() -> Sentence<'static> {
    Sentence::plain("contract.explained.breaking.means", "A client written against the contract released fails on the service as it is.")
}

/// It is said of an API's contract: its operations, each a request an application answers, and the types they read and answer with.
#[cfg(feature = "problem")]
pub(crate) const fn explained_breaking_todo() -> Sentence<'static> {
    Sentence::plain("contract.explained.breaking.todo", "Keep what the clients use as it was, or release the contract as a new version.")
}
