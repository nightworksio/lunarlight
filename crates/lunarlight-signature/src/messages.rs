//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-catalog`, and never by hand: a test fails
//! where the two differ.

use lunarlight_said::{Message, Name, Says, Whole};
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// The message is one sent over HTTP. The component is the name of a part of it, such as a header's, and whoever signed wrote it.
pub(crate) fn base_missing(component: &str) -> Message<'_> {
    let english = format!("the message has no {component}, which the signature covers");
    Message::new("signature.base.missing", english)
        .private("component", component)
}

/// The message is one sent over HTTP. The component is the name of a part of it, such as a header's, and whoever signed wrote it.
pub(crate) fn base_broken(component: &str) -> Message<'_> {
    let english = format!("the message's {component} holds a line break, so it cannot be signed");
    Message::new("signature.base.broken", english)
        .private("component", component)
}

/// The message is one sent over HTTP. The component is the name of a part of it, a header's. A dictionary is one of the forms a header is written in, of names with a value each.
pub(crate) fn base_not_a_dictionary(component: &str) -> Message<'_> {
    let english = format!("the message's {component} is not a dictionary");
    Message::new("signature.base.not_a_dictionary", english)
        .private("component", component)
}

/// The component is the name of a part of a message sent over HTTP, such as a header's, and whoever signed wrote it.
pub(crate) fn base_repeated(component: &str) -> Message<'_> {
    let english = format!("the signature covers {component} twice");
    Message::new("signature.base.repeated", english)
        .private("component", component)
}

/// A structured field is a header written in one of a few forms, and a parameter one of the values in it.
pub(crate) const fn base_unwritable() -> Message<'static> {
    Message::plain("signature.base.unwritable", "a parameter cannot be written in a structured field")
}

/// The target is the address a request was sent to. User information is a name and a password written before the host.
pub(crate) const fn target() -> Message<'static> {
    Message::plain("signature.target", "the request's target is not an absolute URI with a host and no user information")
}

/// The message is one sent over HTTP. None of its signatures is one the receiver looks for.
pub(crate) const fn shown_unsigned() -> Message<'static> {
    Message::plain("signature.shown.unsigned", "the message carries no such signature")
}

/// The field is the name of a header a signature is sent in.
pub(crate) fn shown_too_long(field: &str, most: impl Into<Whole>) -> Message<'_> {
    let most: Whole = most.into();
    let english = if most.get() == 1 {
        format!("the {field} field holds more than the 1 byte read")
    } else {
        format!("the {field} field holds more than the {most} bytes read")
    };
    Message::new("signature.shown.too_long", english)
        .public("field", field)
        .public("most", most)
}

/// The field is the name of a header a signature is sent in. A dictionary is one of the forms a header is written in, of names with a value each.
pub(crate) fn shown_malformed(field: &str) -> Message<'_> {
    let english = format!("the {field} field is not a dictionary");
    Message::new("signature.shown.malformed", english)
        .public("field", field)
}

/// A component is a part of a message a signature covers, and one that is derived is worked out from the message, such as its method.
pub(crate) const fn shown_component() -> Message<'static> {
    Message::plain("signature.shown.component", "the signature covers a component that is not derived")
}

/// A parameter says something of the signature, such as when it was made.
pub(crate) const fn shown_parameter() -> Message<'static> {
    Message::plain("signature.shown.parameter", "a parameter of the signature is not of its type")
}

/// A message names each of its signatures by a label.
pub(crate) const fn shown_no_signature() -> Message<'static> {
    Message::plain("signature.shown.no_signature", "no signature travels under its label")
}

/// An algorithm is a way to sign.
pub(crate) const fn shown_algorithm() -> Message<'static> {
    Message::plain("signature.shown.algorithm", "the signature names another algorithm than its key's")
}

/// A nonce is a value that is used once, so that a message that is sent again is found.
pub(crate) const fn shown_unnonced() -> Message<'static> {
    Message::plain("signature.shown.unnonced", "the signature carries no nonce")
}

/// It is said of a signature of a message sent over HTTP.
pub(crate) const fn shown_undated() -> Message<'static> {
    Message::plain("signature.shown.undated", "the signature does not say when it was made")
}

/// It is said of a signature of a message sent over HTTP.
pub(crate) const fn shown_unexpiring() -> Message<'static> {
    Message::plain("signature.shown.unexpiring", "the signature does not say when it expires")
}

/// It is said of a signature of a message sent over HTTP.
pub(crate) const fn shown_lasting() -> Message<'static> {
    Message::plain("signature.shown.lasting", "the signature lasts longer than allowed")
}

/// It is said of a signature of a message sent over HTTP. The component is the name of a part of the message the receiver asks to be signed, such as a header's.
pub(crate) fn refused_uncovered(component: &str) -> Message<'_> {
    let english = format!("the signature does not cover {component}");
    Message::new("signature.refused.uncovered", english)
        .public("component", component)
}

/// It is said of a signature of a message sent over HTTP.
pub(crate) const fn refused_early() -> Message<'static> {
    Message::plain("signature.refused.early", "the signature was made later than now")
}

/// It is said of a signature of a message sent over HTTP.
pub(crate) const fn refused_expired() -> Message<'static> {
    Message::plain("signature.refused.expired", "the signature has expired")
}

/// Signature is the name of a header and stays as it is.
pub(crate) const fn draft_unsigned() -> Message<'static> {
    Message::plain("signature.draft.unsigned", "the request carries no Signature header")
}

/// Signature is the name of a header and stays as it is.
pub(crate) fn draft_too_long(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = if most.get() == 1 {
        String::from("the Signature header holds more than the 1 byte read")
    } else {
        format!("the Signature header holds more than the {most} bytes read")
    };
    Message::new("signature.draft.too_long", english)
        .public("most", most)
}

/// The field is the name of a header.
pub(crate) fn draft_malformed(field: &str) -> Message<'_> {
    let english = format!("the {field} header is not in its form");
    Message::new("signature.draft.malformed", english)
        .public("field", field)
}

/// An algorithm is a way to sign.
pub(crate) const fn draft_algorithm() -> Message<'static> {
    Message::plain("signature.draft.algorithm", "the signature names an algorithm that is not read")
}

/// A signature lists the names of the headers it covers.
pub(crate) fn draft_too_many(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = if most.get() == 1 {
        String::from("the signature covers more than the 1 name read")
    } else {
        format!("the signature covers more than the {most} names read")
    };
    Message::new("signature.draft.too_many", english)
        .public("most", most)
}

/// A signature lists the names of the headers it covers. A name in parentheses, such as `(created)`, is of something that is no header.
pub(crate) const fn draft_component() -> Message<'static> {
    Message::plain("signature.draft.component", "the signature covers a name in parentheses that is not known")
}

/// A signature lists the names of the headers it covers, and this one lists none.
pub(crate) const fn draft_nothing() -> Message<'static> {
    Message::plain("signature.draft.nothing", "the signature covers nothing")
}

/// A key is what a request is signed with, and its id the name it is known by.
pub(crate) const fn draft_key_id() -> Message<'static> {
    Message::plain("signature.draft.key_id", "the key's id cannot be written in a header")
}

/// The name is of a header, and whoever signed the request wrote it.
pub(crate) fn draft_missing(name: &str) -> Message<'_> {
    let english = format!("the request has no {name}, which the signature covers");
    Message::new("signature.draft.missing", english)
        .private("name", name)
}

/// The name is of a header, and whoever signed the request wrote it.
pub(crate) fn draft_broken(name: &str) -> Message<'_> {
    let english = format!("the request's {name} holds a line break, so it cannot be signed");
    Message::new("signature.draft.broken", english)
        .private("name", name)
}

/// A signature can say when it was made and when it expires, and cover both. Some names of an algorithm, a way to sign, are from before it could.
pub(crate) const fn draft_legacy() -> Message<'static> {
    Message::plain("signature.draft.legacy", "the signature covers its own times under an algorithm name older than them")
}

/// It is said of a signature of a request.
pub(crate) const fn draft_undated() -> Message<'static> {
    Message::plain("signature.draft.undated", "the signature covers no time it was made at")
}

/// A replay is a request somebody copied and sent again.
pub(crate) const fn draft_stale() -> Message<'static> {
    Message::plain("signature.draft.stale", "the signature was made too long ago, so it is taken for a replay; check that the sender's clock and the receiver's are set right")
}

/// An algorithm is a way to sign. The parameter `alg` of a signature names one, and stays as it is. The algorithm is a message of its own, which names it.
pub(crate) fn algorithm_parameter(used: &dyn Says) -> Message<'_> {
    let english = format!("the signature's alg parameter does not name {used}, the algorithm its key is used with");
    Message::new("signature.algorithm.parameter", english)
        .public("used", used.said())
}

/// An algorithm is a way to sign, and a signature names the one it was made by. The algorithm is a message of its own, which names it.
pub(crate) fn algorithm_draft(used: &dyn Says) -> Message<'_> {
    let english = format!("the signature's algorithm does not name {used}, the algorithm its key is used with");
    Message::new("signature.algorithm.draft", english)
        .public("used", used.said())
}

/// The message is one sent over HTTP, and the key the one the receiver knows the sender by.
pub(crate) const fn forged_signature() -> Message<'static> {
    Message::plain("signature.forged.signature", "the signature is not the key's signature of the message")
}

/// A proof is a signature a JSON document carries, and the key the one the receiver found for it.
pub(crate) const fn forged_proof() -> Message<'static> {
    Message::plain("signature.forged.proof", "the proof is not the key's signature of the document")
}

/// The digest is of the body of a message sent over HTTP, and is sent in a header of its own, the field.
pub(crate) fn digest_too_long(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = if most.get() == 1 {
        String::from("the digest field is longer than 1 byte")
    } else {
        format!("the digest field is longer than {most} bytes")
    };
    Message::new("signature.digest.too_long", english)
        .public("most", most)
}

/// The digest is of the body of a message sent over HTTP, and is sent in a header of its own, the field.
pub(crate) const fn digest_malformed() -> Message<'static> {
    Message::plain("signature.digest.malformed", "the digest field is not a dictionary of digests")
}

/// The digest is of the body of a message sent over HTTP, and is sent in a header of its own, the field.
pub(crate) const fn digest_unknown() -> Message<'static> {
    Message::plain("signature.digest.unknown", "the digest field names no algorithm that is checked")
}

/// The digest is of the body of a message sent over HTTP. The algorithm is the name of the one it was made by, such as sha-256.
pub(crate) fn digest_mismatch(hash: Name) -> Message<'static> {
    let english = format!("the {hash} digest is not the body's");
    Message::new("signature.digest.mismatch", english)
        .public("hash", hash)
}

/// The reason is a message of its own, which says why the document is not JSON that is read.
pub(crate) fn proof_unreadable(reason: &dyn Says) -> Message<'_> {
    let english = format!("the document cannot be read: {reason}");
    Message::new("signature.proof.unreadable", english)
        .public("reason", reason.said())
}

/// A proof is a signature a JSON document carries.
pub(crate) const fn proof_not_an_object() -> Message<'static> {
    Message::plain("signature.proof.not_an_object", "only a JSON object carries a proof")
}

/// A proof is a signature a JSON document carries.
pub(crate) const fn proof_unproved() -> Message<'static> {
    Message::plain("signature.proof.unproved", "the document carries no proof")
}

/// A proof is a signature a JSON document carries. The suite is the name of the one way of making it that is read, and the fault one of the messages under `shape`.
pub(crate) fn proof_shape(suite: Name, fault: &dyn Says) -> Message<'_> {
    let english = format!("the proof is not an {suite} proof: {fault}");
    Message::new("signature.proof.shape", english)
        .public("suite", suite)
        .public("fault", fault.said())
}

/// A proof is a signature a JSON document carries. `@context` is the name of a member of it and stays as it is.
pub(crate) const fn proof_context() -> Message<'static> {
    Message::plain("signature.proof.context", "the proof's @context is not the start of the document's")
}

/// The canonical form of a document is the one way to write it that everybody signs. The reason is a message of its own.
pub(crate) fn proof_uncanonical(reason: &dyn Says) -> Message<'_> {
    let english = format!("the document has no canonical form: {reason}");
    Message::new("signature.proof.uncanonical", english)
        .public("reason", reason.said())
}

/// A proof is a signature a JSON document carries. The name is of a member of the proof, and an option one the program asked to be added to it.
pub(crate) fn proof_reserved(name: &str) -> Message<'_> {
    let english = format!("the proof writes {name} itself, so no option may name it");
    Message::new("signature.proof.reserved", english)
        .public("name", name)
}

/// A proof is a signature a JSON document carries. Its purpose is what it was made for, such as to vouch for the document.
pub(crate) const fn proof_purpose() -> Message<'static> {
    Message::plain("signature.proof.purpose", "the proof is for another purpose")
}

/// A proof is a signature a JSON document carries.
pub(crate) const fn proof_undated() -> Message<'static> {
    Message::plain("signature.proof.undated", "the proof does not say when it was made")
}

/// A proof is a signature a JSON document carries.
pub(crate) const fn proof_early() -> Message<'static> {
    Message::plain("signature.proof.early", "the proof was made later than now")
}

/// A proof is a signature a JSON document carries.
pub(crate) const fn proof_expired() -> Message<'static> {
    Message::plain("signature.proof.expired", "the proof has expired")
}

/// It ends the message `proof.shape`. A proof is a signature a JSON document carries.
pub(crate) const fn shape_not_one_object() -> Message<'static> {
    Message::plain("signature.shape.not_one_object", "it is not one object")
}

/// It ends the message `proof.shape`. `DataIntegrityProof` is a value the proof has to hold and stays as it is.
pub(crate) const fn shape_proof_type() -> Message<'static> {
    Message::plain("signature.shape.proof_type", "its type is not DataIntegrityProof")
}

/// It ends the message `proof.shape`. The cryptosuite is the way the proof was made.
pub(crate) const fn shape_cryptosuite() -> Message<'static> {
    Message::plain("signature.shape.cryptosuite", "its cryptosuite is another one")
}

/// It ends the message `proof.shape`. `proofValue` is the name of a member, Ed25519 of a way to sign, and base58btc of a way to write bytes as text.
pub(crate) const fn shape_proof_value() -> Message<'static> {
    Message::plain("signature.shape.proof_value", "its proofValue is not an Ed25519 signature in base58btc")
}

/// It ends the message `proof.shape`. The verification method is the address of the key the proof is checked with.
pub(crate) const fn shape_no_method() -> Message<'static> {
    Message::plain("signature.shape.no_method", "it names no verification method")
}

/// It ends the message `proof.shape`. The purpose is what the proof was made for.
pub(crate) const fn shape_no_purpose() -> Message<'static> {
    Message::plain("signature.shape.no_purpose", "it names no purpose")
}

/// It ends the message `proof.shape`. `created` and `expires` are the names of members and stay as they are.
pub(crate) const fn shape_time() -> Message<'static> {
    Message::plain("signature.shape.time", "its created or its expires is not a string")
}

/// It is said of a message sent over HTTP, a body or a document whose signature was refused.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unacted() -> Sentence<'static> {
    Sentence::plain("signature.explained.unacted", "It was not acted on.")
}

/// It is said where a signature could not be made or checked.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unsigned() -> Sentence<'static> {
    Sentence::plain("signature.explained.unsigned", "Nothing was signed or checked.")
}

/// The receiver is the program that says so, and an algorithm a way to sign.
#[cfg(feature = "problem")]
pub(crate) const fn explained_sender() -> Sentence<'static> {
    Sentence::plain("signature.explained.sender", "If the sender did sign it, check that it signs with the key and the algorithm this receiver expects.")
}

/// The receiver is the program that says so. The detail is a sentence beside this one.
#[cfg(feature = "problem")]
pub(crate) const fn explained_demanded() -> Sentence<'static> {
    Sentence::plain("signature.explained.demanded", "Ask the sender to sign it as this receiver demands: the detail says what it left out.")
}

/// The machine is the one the program that says so runs on.
#[cfg(feature = "problem")]
pub(crate) const fn explained_clocks() -> Sentence<'static> {
    Sentence::plain("signature.explained.clocks", "Check that the clocks of the sender and of this machine are right.")
}

/// The message is one sent over HTTP.
#[cfg(feature = "problem")]
pub(crate) const fn explained_refused_what() -> Sentence<'static> {
    Sentence::plain("signature.explained.refused_what", "A message's signature was refused.")
}

/// The signature base is the text a signature is made over. The message is one sent over HTTP.
#[cfg(feature = "problem")]
pub(crate) const fn explained_base_what() -> Sentence<'static> {
    Sentence::plain("signature.explained.base_what", "No signature base could be made of the message.")
}

/// The message is one sent over HTTP, and a signature covers the parts of it that it was made over. The detail is a sentence beside this one.
#[cfg(feature = "problem")]
pub(crate) const fn explained_base_todo() -> Sentence<'static> {
    Sentence::plain("signature.explained.base_todo", "Cover only what the message holds, each part once and without a line break, as the detail says.")
}

/// ASCII is the set of plain characters.
#[cfg(feature = "problem")]
pub(crate) const fn explained_key_id_todo() -> Sentence<'static> {
    Sentence::plain("signature.explained.key_id_todo", "Give the key an id of printable ASCII without a quote.")
}

/// The message is one sent over HTTP. An algorithm is a way to sign.
#[cfg(feature = "problem")]
pub(crate) const fn explained_algorithm_what() -> Sentence<'static> {
    Sentence::plain("signature.explained.algorithm_what", "A message's signature names another algorithm than its key's.")
}

/// An algorithm is a way to sign.
#[cfg(feature = "problem")]
pub(crate) const fn explained_algorithm_todo() -> Sentence<'static> {
    Sentence::plain("signature.explained.algorithm_todo", "Name the algorithm the key is used with, or leave the name out.")
}

/// A digest is a short value worked out from the whole body of a message, by which a change is seen.
#[cfg(feature = "problem")]
pub(crate) const fn explained_digest_what() -> Sentence<'static> {
    Sentence::plain("signature.explained.digest_what", "A body's digest was refused.")
}

/// The body is that of a message sent over HTTP.
#[cfg(feature = "problem")]
pub(crate) const fn explained_digest_mismatch_todo() -> Sentence<'static> {
    Sentence::plain("signature.explained.digest_mismatch_todo", "If the sender did send it, check that nothing changed the body on the way.")
}

/// SHA-256 and SHA-512 are the names of ways to make a digest, and RFC 9530 of the standard that says how one is sent.
#[cfg(feature = "problem")]
pub(crate) const fn explained_digest_todo() -> Sentence<'static> {
    Sentence::plain("signature.explained.digest_todo", "Ask the sender for a digest of SHA-256 or SHA-512, written as RFC 9530 writes one.")
}

/// A proof is a signature a JSON document carries.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unproved_what() -> Sentence<'static> {
    Sentence::plain("signature.explained.unproved_what", "A document could not be proved.")
}

/// The options are what the program asked to be added to a proof, which is a signature a JSON document carries.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unproved_todo() -> Sentence<'static> {
    Sentence::plain("signature.explained.unproved_todo", "Leave out of the options the members a proof writes itself.")
}

/// A proof is a signature a JSON document carries.
#[cfg(feature = "problem")]
pub(crate) const fn explained_proof_what() -> Sentence<'static> {
    Sentence::plain("signature.explained.proof_what", "A document's proof was refused.")
}

/// The document is JSON, and the whole of it one object.
#[cfg(feature = "problem")]
pub(crate) const fn explained_document_todo() -> Sentence<'static> {
    Sentence::plain("signature.explained.document_todo", "Check that the document is the JSON object the sender sent, whole.")
}

/// A proof is a signature a JSON document carries. Its cryptosuite is the way it was made, and its purpose what it was made for.
#[cfg(feature = "problem")]
pub(crate) const fn explained_proof_todo() -> Sentence<'static> {
    Sentence::plain("signature.explained.proof_todo", "If the sender did prove it, check that its proof is of the cryptosuite and the purpose this receiver demands.")
}
