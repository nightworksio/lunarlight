//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-catalog`, and never by hand: a test fails
//! where the two differ.

use lunarlight_said::Message;
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// The trusted root is a file that lists the authorities and the logs that are trusted.
pub(crate) const fn kind_trusted_root() -> Message<'static> {
    Message::plain("sigstore.kind.trusted_root", "the trusted root is not JSON a trusted root is read from")
}

/// The rule says whose signature is taken.
pub(crate) const fn kind_rule() -> Message<'static> {
    Message::plain("sigstore.kind.rule", "the rule is too long, or takes anything at all")
}

/// A bundle is the file a signature travels in.
pub(crate) const fn kind_bundle() -> Message<'static> {
    Message::plain("sigstore.kind.bundle", "the bundle is not JSON of a bundle's shape, or holds more than is read")
}

/// A bundle is the file a signature travels in, and its media type says which version of it.
pub(crate) const fn kind_media_type() -> Message<'static> {
    Message::plain("sigstore.kind.media_type", "the bundle is of a media type that is not read")
}

/// A bundle is the file a signature travels in. The certificate would say who signed.
pub(crate) const fn kind_no_certificate() -> Message<'static> {
    Message::plain("sigstore.kind.no_certificate", "the bundle names a key and carries no certificate")
}

/// The certificate says who signed.
pub(crate) const fn kind_certificate() -> Message<'static> {
    Message::plain("sigstore.kind.certificate", "the signing certificate cannot be read")
}

/// A bundle is the file a signature travels in. It signs a file itself, or a statement about one.
pub(crate) const fn kind_content() -> Message<'static> {
    Message::plain("sigstore.kind.content", "the bundle signs another form of content than was asked for")
}

/// A bundle is the file a signature travels in. Whoever checks it chose the versions that count.
pub(crate) const fn kind_version() -> Message<'static> {
    Message::plain("sigstore.kind.version", "the bundle came as a version that does not count here")
}

/// A transparency log is a public list every signature is entered in.
pub(crate) const fn kind_no_entry() -> Message<'static> {
    Message::plain("sigstore.kind.no_entry", "the signature is in no transparency log")
}

/// A timestamp says when a signature was made, signed by an authority that vouches for the time.
pub(crate) const fn kind_timestamp() -> Message<'static> {
    Message::plain("sigstore.kind.timestamp", "a timestamp is not a trusted authority's of this signature")
}

/// A transparency log is a public list every signature is entered in.
pub(crate) const fn kind_log() -> Message<'static> {
    Message::plain("sigstore.kind.log", "the transparency log is not one trusted when the signature was made")
}

/// The log is a public list every signature is entered in, and the entry this signature's.
pub(crate) const fn kind_promise() -> Message<'static> {
    Message::plain("sigstore.kind.promise", "the log's promise to include the entry is not signed by it")
}

/// The log is a public list every signature is entered in, and the entry this signature's.
pub(crate) const fn kind_no_proof() -> Message<'static> {
    Message::plain("sigstore.kind.no_proof", "the entry carries no proof that the log includes it")
}

/// The log is a public list every signature is entered in, and a checkpoint what it signs to say how it stands.
pub(crate) const fn kind_checkpoint() -> Message<'static> {
    Message::plain("sigstore.kind.checkpoint", "the checkpoint is not one the log signed")
}

/// The entry is a signature's in a public list, and a checkpoint what the list signs to say how it stands.
pub(crate) const fn kind_proof() -> Message<'static> {
    Message::plain("sigstore.kind.proof", "the proof does not lead from the entry to the checkpoint")
}

/// What says so would be a log or an authority that vouches for the time.
pub(crate) const fn kind_no_time() -> Message<'static> {
    Message::plain("sigstore.kind.no_time", "nothing trusted says when the signature was made")
}

/// The time it is checked is that of the machine that says so.
pub(crate) const fn kind_ahead() -> Message<'static> {
    Message::plain("sigstore.kind.ahead", "the signature was made later than it is checked")
}

/// The certificate says who signed, and an authority issues it.
pub(crate) const fn kind_chain() -> Message<'static> {
    Message::plain("sigstore.kind.chain", "the signing certificate is not a trusted authority's")
}

/// The log is a public list every certificate is entered in.
pub(crate) const fn kind_unlisted() -> Message<'static> {
    Message::plain("sigstore.kind.unlisted", "no trusted log says it was handed the signing certificate")
}

/// The certificate says who signed: a person's address, or a build.
pub(crate) const fn kind_identity() -> Message<'static> {
    Message::plain("sigstore.kind.identity", "the signing certificate names no one identity")
}

/// The issuer is the service the signer logged in at.
pub(crate) const fn kind_issuer() -> Message<'static> {
    Message::plain("sigstore.kind.issuer", "the identity was vouched for by another issuer than expected")
}

/// The identity is who signed: a person's address, or a build.
pub(crate) const fn kind_subject() -> Message<'static> {
    Message::plain("sigstore.kind.subject", "the identity is another than expected")
}

/// The certificate says who signed, and more of it, such as the project a build is of.
pub(crate) const fn kind_claim() -> Message<'static> {
    Message::plain("sigstore.kind.claim", "the certificate says something else of the identity than expected")
}

/// The log is a public list every signature is entered in.
pub(crate) const fn kind_entry() -> Message<'static> {
    Message::plain("sigstore.kind.entry", "the log's entry is not of this signature")
}

/// The log is a public list every signature is entered in. Whoever checks it chose the kinds of entry that count.
pub(crate) const fn kind_entry_kind() -> Message<'static> {
    Message::plain("sigstore.kind.entry_kind", "the log's entry is of a kind that does not count here")
}

/// It is said of a signature that is not that of the content and the key.
pub(crate) const fn kind_signature() -> Message<'static> {
    Message::plain("sigstore.kind.signature", "the signature does not hold")
}

/// A bundle is the file a signature travels in. A digest is a short value worked out from all of a file, by which a change is seen.
pub(crate) const fn kind_digest() -> Message<'static> {
    Message::plain("sigstore.kind.digest", "the digest the bundle names is not the message's")
}

/// The envelope is what a signed statement is put in, and in-toto the name of the form a statement is written in.
pub(crate) const fn kind_payload_type() -> Message<'static> {
    Message::plain("sigstore.kind.payload_type", "the envelope does not hold an in-toto statement")
}

/// A statement says something of a file, such as how it was built.
pub(crate) const fn kind_statement() -> Message<'static> {
    Message::plain("sigstore.kind.statement", "what was signed is not a statement that is read")
}

/// An artifact is a file or an image somebody publishes.
pub(crate) const fn kind_artifact() -> Message<'static> {
    Message::plain("sigstore.kind.artifact", "what was signed is of another artifact")
}

/// The key may be of a kind that is not checked here.
pub(crate) const fn kind_unverifiable() -> Message<'static> {
    Message::plain("sigstore.kind.unverifiable", "the signature could not be checked")
}

/// It is said where the signature of a program or a file is not taken.
#[cfg(feature = "problem")]
pub(crate) const fn explained_untrusted() -> Sentence<'static> {
    Sentence::plain("sigstore.explained.untrusted", "What was signed is not to be trusted.")
}

/// It is said where a signature could not be looked at.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unchecked() -> Sentence<'static> {
    Sentence::plain("sigstore.explained.unchecked", "Nothing was checked.")
}

/// The trusted root is a file that lists the authorities and the logs that are trusted.
#[cfg(feature = "problem")]
pub(crate) const fn explained_trusted_root_what() -> Sentence<'static> {
    Sentence::plain("sigstore.explained.trusted_root.what", "The trusted root cannot be read.")
}

/// TUF is the name of a standard to fetch such a file by, and what is between backticks a command.
#[cfg(feature = "problem")]
pub(crate) const fn explained_trusted_root_todo() -> Sentence<'static> {
    Sentence::plain("sigstore.explained.trusted_root.todo", "Fetch it again with a TUF client, such as `cosign trusted-root create`.")
}

/// The rule says whose signature is taken.
#[cfg(feature = "problem")]
pub(crate) const fn explained_rule_what() -> Sentence<'static> {
    Sentence::plain("sigstore.explained.rule.what", "The rule the signer is held to holds nobody to anything, or is too long.")
}

/// The issuer is the service the signer logged in at, and the identity who signed.
#[cfg(feature = "problem")]
pub(crate) const fn explained_rule_todo() -> Sentence<'static> {
    Sentence::plain("sigstore.explained.rule.todo", "Write the issuer or the identity out, with a `*` for one part of it at most.")
}

/// The signature is that of a program or a file.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unread_what() -> Sentence<'static> {
    Sentence::plain("sigstore.explained.unread.what", "The signature cannot be read.")
}

/// It is the signature, and the bundle format the form of the file it travels in.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unread_todo() -> Sentence<'static> {
    Sentence::plain("sigstore.explained.unread.todo", "Fetch it again, and have it made again in the bundle format, version 0.3, where it still cannot be read.")
}

/// It is a program or a file.
#[cfg(feature = "problem")]
pub(crate) const fn explained_keyed_what() -> Sentence<'static> {
    Sentence::plain("sigstore.explained.keyed.what", "It was signed with a key and not by an identity.")
}

/// Keyless is signing by an identity, with a certificate that is good for minutes.
#[cfg(feature = "problem")]
pub(crate) const fn explained_keyed_todo() -> Sentence<'static> {
    Sentence::plain("sigstore.explained.keyed.todo", "Check it against that key, or have it signed keylessly.")
}

/// It is a program or a file.
#[cfg(feature = "problem")]
pub(crate) const fn explained_signer_what() -> Sentence<'static> {
    Sentence::plain("sigstore.explained.signer.what", "It was signed by somebody else than expected.")
}

/// The identity is who is expected to have signed.
#[cfg(feature = "problem")]
pub(crate) const fn explained_signer_todo() -> Sentence<'static> {
    Sentence::plain("sigstore.explained.signer.todo", "Find out who published it. Change the identity expected only where its owner says it changed.")
}

/// The signature is that of a program or a file, and public where it is entered in a public list.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unproved_what() -> Sentence<'static> {
    Sentence::plain("sigstore.explained.unproved.what", "The signature comes without the proof of when it was made, or that it is public.")
}

/// The log is a public list every signature is entered in, and a private instance an organisation's own.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unproved_todo() -> Sentence<'static> {
    Sentence::plain("sigstore.explained.unproved.todo", "Have it signed again with a log and a timestamp, or say that a private instance keeps none.")
}

/// The trusted root is a file that lists the authorities and the logs that are trusted.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unvouched_what() -> Sentence<'static> {
    Sentence::plain("sigstore.explained.unvouched.what", "The trusted root does not vouch for the signature.")
}

/// The instance is the one of Sigstore's services the signature was made with.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unvouched_todo() -> Sentence<'static> {
    Sentence::plain("sigstore.explained.unvouched.todo", "Renew the trusted root, and see that it is of the instance that signed.")
}

/// It is a program or a file.
#[cfg(feature = "problem")]
pub(crate) const fn explained_ahead_what() -> Sentence<'static> {
    Sentence::plain("sigstore.explained.ahead.what", "It was signed later than it is checked.")
}

/// The clock of that machine may be wrong.
#[cfg(feature = "problem")]
pub(crate) const fn explained_ahead_todo() -> Sentence<'static> {
    Sentence::plain("sigstore.explained.ahead.todo", "Set the clock of the machine that checks it.")
}

/// It is said where a statement about a file was signed and not the file, or the other way round.
#[cfg(feature = "problem")]
pub(crate) const fn explained_content_what() -> Sentence<'static> {
    Sentence::plain("sigstore.explained.content.what", "Something else was signed than what was asked about.")
}

/// An attestation is a signed statement about a file.
#[cfg(feature = "problem")]
pub(crate) const fn explained_content_todo() -> Sentence<'static> {
    Sentence::plain("sigstore.explained.content.todo", "Ask for the signature of the file, or for the attestation, whichever it is.")
}

/// The signature is that of a program or a file.
#[cfg(feature = "problem")]
pub(crate) const fn explained_uncounted_what() -> Sentence<'static> {
    Sentence::plain("sigstore.explained.uncounted.what", "The signature is of a form that does not count here.")
}

/// Whoever checks the signature chose the forms that count.
#[cfg(feature = "problem")]
pub(crate) const fn explained_uncounted_todo() -> Sentence<'static> {
    Sentence::plain("sigstore.explained.uncounted.todo", "Have it signed again in a form that counts, or let this one count too.")
}

/// The signature is that of a program or a file.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unverifiable_what() -> Sentence<'static> {
    Sentence::plain("sigstore.explained.unverifiable.what", "The signature could not be checked.")
}

/// An implementation is a library that checks signatures, and an algorithm a way to sign.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unverifiable_todo() -> Sentence<'static> {
    Sentence::plain("sigstore.explained.unverifiable.todo", "Check it with an implementation that takes the key's algorithm.")
}

/// The signature came with a program or a file.
#[cfg(feature = "problem")]
pub(crate) const fn explained_other_what() -> Sentence<'static> {
    Sentence::plain("sigstore.explained.other.what", "The signature is not of what it comes with.")
}

/// Both are the signature and what it came with.
#[cfg(feature = "problem")]
pub(crate) const fn explained_other_todo() -> Sentence<'static> {
    Sentence::plain("sigstore.explained.other.todo", "Fetch both again from where they were published, and do not use them where that changes nothing.")
}
