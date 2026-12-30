//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-catalog`, and never by hand: a test fails
//! where the two differ.

use lunarlight_said::{Message, Says, Whole};
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// The document is JSON another server wrote.
pub(crate) const fn kind_too_large() -> Message<'static> {
    Message::plain("activitypub.kind.too_large", "the document is longer than is read")
}

/// The document is JSON another server wrote, whose lists and objects stand within each other.
pub(crate) const fn kind_too_deep() -> Message<'static> {
    Message::plain("activitypub.kind.too_deep", "the document nests deeper than is read")
}

/// The document is what another server wrote.
pub(crate) const fn kind_not_json() -> Message<'static> {
    Message::plain("activitypub.kind.not_json", "the document is not JSON")
}

/// The document is JSON another server wrote. A key is the name of a value in it.
pub(crate) const fn kind_repeated() -> Message<'static> {
    Message::plain("activitypub.kind.repeated", "the document has an object with a key more than once")
}

/// The document is JSON another server wrote.
pub(crate) const fn kind_not_object() -> Message<'static> {
    Message::plain("activitypub.kind.not_object", "the document is not a JSON object")
}

/// The document is JSON another server wrote. Activity Streams is the name of the vocabulary it has to name, and its context the address of that.
pub(crate) const fn kind_context() -> Message<'static> {
    Message::plain("activitypub.kind.context", "the document does not name the Activity Streams context")
}

/// The document is JSON another server wrote, and a member a value in it with its name.
pub(crate) const fn kind_missing() -> Message<'static> {
    Message::plain("activitypub.kind.missing", "the document lacks a member that is read")
}

/// The document is JSON another server wrote, and a member a value in it with its name.
pub(crate) const fn kind_shape() -> Message<'static> {
    Message::plain("activitypub.kind.shape", "the document has a member that is not of the type it must be")
}

/// An id is the address by which servers name an actor or an activity.
pub(crate) const fn kind_bad_id() -> Message<'static> {
    Message::plain("activitypub.kind.bad_id", "the id is not an HTTPS URL naming a host, written as a URL parser writes it")
}

/// The document is JSON another server wrote. An actor is somebody with an account, and the key what it signs with.
pub(crate) const fn kind_misnamed() -> Message<'static> {
    Message::plain("activitypub.kind.misnamed", "the document is not the one it was fetched as, or names another actor as the key's owner")
}

/// The document is JSON another server wrote. An actor is somebody with an account.
pub(crate) const fn kind_not_actor() -> Message<'static> {
    Message::plain("activitypub.kind.not_actor", "the document is not an actor's")
}

/// The document is JSON another server wrote. The key is what an actor signs with, and the id its address.
pub(crate) const fn kind_no_key() -> Message<'static> {
    Message::plain("activitypub.kind.no_key", "the document holds no key under the id asked for")
}

/// PEM is a way to write a key as text.
pub(crate) const fn kind_bad_key() -> Message<'static> {
    Message::plain("activitypub.kind.bad_key", "the key's PEM is not a public key that is read")
}

/// An actor is somebody with an account, and the key what it signs with.
pub(crate) const fn kind_unconfirmed() -> Message<'static> {
    Message::plain("activitypub.kind.unconfirmed", "the actor the key names as its owner does not list the key")
}

/// An inbox is the address an actor takes activities at, and an origin the scheme, host and port of an address.
pub(crate) const fn kind_no_inbox() -> Message<'static> {
    Message::plain("activitypub.kind.no_inbox", "the actor names no inbox on its own origin")
}

/// `ActivityPub` JSON is the kind of answer that was asked for.
pub(crate) const fn kind_not_activity_json() -> Message<'static> {
    Message::plain("activitypub.kind.not_activity_json", "the server did not answer the document as ActivityPub JSON")
}

/// The status of the answer, a number, follows it.
pub(crate) const fn kind_status() -> Message<'static> {
    Message::plain("activitypub.kind.status", "the server did not answer with a success")
}

/// A delivery is a request that brings an activity to an inbox, signed by its sender.
pub(crate) const fn kind_misdirected() -> Message<'static> {
    Message::plain("activitypub.kind.misdirected", "the delivery was signed for another host")
}

/// An algorithm is a way to sign. A delivery is a request that brings an activity to an inbox.
pub(crate) const fn kind_algorithm() -> Message<'static> {
    Message::plain("activitypub.kind.algorithm", "the signature names an algorithm no actor's key is used with, or the key is of a kind no delivery is signed with")
}

/// A delivery is a request that brings an activity to an inbox. Its digest is a short value worked out from its body, by which a change is seen. The reason is a message of its own.
pub(crate) fn kind_digest(reason: &dyn Says) -> Message<'_> {
    let english = format!("the delivery's digest does not name its body: {reason}");
    Message::new("activitypub.kind.digest", english)
        .public("reason", reason.said())
}

/// A delivery is a request that brings an activity to an inbox, signed by its sender.
pub(crate) const fn kind_forged() -> Message<'static> {
    Message::plain("activitypub.kind.forged", "the delivery's signature is not the key's")
}

/// A delivery is a request that brings an activity to an inbox, signed by its sender. The key is what the sender signs with.
pub(crate) const fn kind_keyless() -> Message<'static> {
    Message::plain("activitypub.kind.keyless", "the delivery's signature names no key")
}

/// An activity is what an actor, somebody with an account, did. An origin is the scheme, host and port of an address.
pub(crate) const fn kind_impersonated() -> Message<'static> {
    Message::plain("activitypub.kind.impersonated", "the activity names an actor other than the owner of the key that signed it, or has its id on another origin")
}

/// A delivery is a request that brings an activity to an inbox, signed by its sender.
pub(crate) const fn kind_signature() -> Message<'static> {
    Message::plain("activitypub.kind.signature", "the delivery's signature is refused")
}

/// The resource is what somebody looks for, an account such as `acct:user@host` or an address.
pub(crate) const fn kind_bad_resource() -> Message<'static> {
    Message::plain("activitypub.kind.bad_resource", "the resource is neither an account nor a URL that is read")
}

/// `WebFinger` is the name of the standard a server is asked by for the address of an account.
pub(crate) const fn kind_no_actor() -> Message<'static> {
    Message::plain("activitypub.kind.no_actor", "the WebFinger answer names no ActivityPub actor")
}

/// `NodeInfo` is the name of the standard a server says by what it is, and a schema a version of the form it says it in.
pub(crate) const fn kind_no_schema() -> Message<'static> {
    Message::plain("activitypub.kind.no_schema", "the NodeInfo discovery lists no schema that is read")
}

/// What is one of the messages under `kind`, and says that a document is longer than is read.
pub(crate) fn part_limit(what: &dyn Says, most: impl Into<Whole>) -> Message<'_> {
    let most: Whole = most.into();
    let english = if most.get() == 1 {
        format!("{what}, which is 1 byte")
    } else {
        format!("{what}, which is {most} bytes")
    };
    Message::new("activitypub.part.limit", english)
        .public("what", what.said())
        .public("most", most)
}

/// What is one of the messages under `kind`. The status is the number a server answers with.
pub(crate) fn part_status(what: &dyn Says, status: impl Into<Whole>) -> Message<'_> {
    let status: Whole = status.into();
    let english = format!("{what} ({status})");
    Message::new("activitypub.part.status", english)
        .public("what", what.said())
        .public("status", status)
}

/// What is one of the messages under `kind`, and says that a signature is refused. The reason is a message of its own.
pub(crate) fn part_signature<'m>(what: &'m dyn Says, reason: &'m dyn Says) -> Message<'m> {
    let english = format!("{what}: {reason}");
    Message::new("activitypub.part.signature", english)
        .public("what", what.said())
        .public("reason", reason.said())
}

/// The activity is what somebody on another server did, brought by a request.
#[cfg(feature = "problem")]
pub(crate) const fn explained_undelivered() -> Sentence<'static> {
    Sentence::plain("activitypub.explained.undelivered", "The activity was not taken, and nothing in it was read.")
}

/// The document is JSON another server wrote.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unread() -> Sentence<'static> {
    Sentence::plain("activitypub.explained.unread", "Nothing the document says was used.")
}

/// A delivery is a request that brings an activity from another server.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unsigned_what() -> Sentence<'static> {
    Sentence::plain("activitypub.explained.unsigned.what", "The delivery is not signed as its sender's.")
}

/// A delivery is a request that brings an activity from another server. NTP is how a machine sets its clock.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unsigned_todo() -> Sentence<'static> {
    Sentence::plain("activitypub.explained.unsigned.todo", "Ask the sending server to sign its deliveries over their target, host, date and digest with the key its actor publishes, and to keep its clock set by NTP.")
}

/// The address is of an account or of a document of another server.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unaddressed_what() -> Sentence<'static> {
    Sentence::plain("activitypub.explained.unaddressed.what", "An address is not one that is read.")
}

/// The server is another one, whose document was asked for.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unaddressed_means() -> Sentence<'static> {
    Sentence::plain("activitypub.explained.unaddressed.means", "Nothing was asked of any server.")
}

/// An id is the address by which servers name an actor or an activity.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unaddressed_todo() -> Sentence<'static> {
    Sentence::plain("activitypub.explained.unaddressed.todo", "Write an account as `user@host` and an id as an HTTPS URL that names a host.")
}

/// The document is JSON another server was asked for.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unanswered_what() -> Sentence<'static> {
    Sentence::plain("activitypub.explained.unanswered.what", "The server did not answer with the document.")
}

/// The document is JSON another server was asked for.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unanswered_todo() -> Sentence<'static> {
    Sentence::plain("activitypub.explained.unanswered.todo", "Check that the address names a document the server serves, then try again.")
}

/// `ActivityPub` is how servers of a social network send each other what their people do.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unreadable_what() -> Sentence<'static> {
    Sentence::plain("activitypub.explained.unreadable.what", "The document cannot be read as ActivityPub.")
}

/// The document is JSON another server wrote.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unreadable_todo() -> Sentence<'static> {
    Sentence::plain("activitypub.explained.unreadable.todo", "Report it to whoever runs the server that wrote it.")
}
