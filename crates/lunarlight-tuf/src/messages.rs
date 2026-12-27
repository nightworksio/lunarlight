//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::{Message, Says};
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// A repository hands out files, each signed, and a target is a file it is there for.
pub(crate) const fn kind_bad_url() -> Message<'static> {
    Message::plain("tuf.kind.bad_url", "the repository's address is not one files are below")
}

/// A repository hands out files, each signed, and a target is a file it is there for. It is said of one of its files. A role is who may sign which files, and the root says who has each.
pub(crate) const fn kind_malformed() -> Message<'static> {
    Message::plain("tuf.kind.malformed", "it is not the JSON its role is written as")
}

/// A repository hands out files, each signed, and a target is a file it is there for. It is said of one of its files.
pub(crate) const fn kind_spec_version() -> Message<'static> {
    Message::plain("tuf.kind.spec_version", "it is written by a version of the specification that is not read")
}

/// A repository hands out files, each signed, and a target is a file it is there for. It is said of one of its files. A hash is a short text by which something is known.
pub(crate) const fn kind_key_id() -> Message<'static> {
    Message::plain("tuf.kind.key_id", "a key is listed under an id that is not its hash")
}

/// A repository hands out files, each signed, and a target is a file it is there for. It is said of one of its files. A role is who may sign which files, and the root says who has each.
pub(crate) const fn kind_signature() -> Message<'static> {
    Message::plain("tuf.kind.signature", "too few of the role's keys signed it")
}

/// A repository hands out files, each signed, and a target is a file it is there for. It is said of one of its files.
pub(crate) const fn kind_unverifiable() -> Message<'static> {
    Message::plain("tuf.kind.unverifiable", "one of its signatures could not be checked")
}

/// A repository hands out files, each signed, and a target is a file it is there for. It is said of one of its files.
pub(crate) const fn kind_rollback() -> Message<'static> {
    Message::plain("tuf.kind.rollback", "it is older than what was trusted before")
}

/// A repository hands out files, each signed, and a target is a file it is there for. It is said of one of its files.
pub(crate) const fn kind_freeze() -> Message<'static> {
    Message::plain("tuf.kind.freeze", "it has expired")
}

/// A repository hands out files, each signed, and a target is a file it is there for. It is said of one of its files.
pub(crate) const fn kind_mix() -> Message<'static> {
    Message::plain("tuf.kind.mix", "it is not the one that is listed")
}

/// A repository hands out files, each signed, and a target is a file it is there for. It is said of one of its files.
pub(crate) const fn kind_too_long() -> Message<'static> {
    Message::plain("tuf.kind.too_long", "it is longer than is read")
}

/// A repository hands out files, each signed, and a target is a file it is there for. A role is who may sign which files, and the root says who has each. A renewal fetches what is new.
pub(crate) const fn kind_too_many_roots() -> Message<'static> {
    Message::plain("tuf.kind.too_many_roots", "more roots follow than are followed at a time; those followed are kept, and the next renewal goes on from there")
}

/// A repository hands out files, each signed, and a target is a file it is there for. A role is who may sign which files, and the root says who has each.
pub(crate) const fn kind_too_many_roles() -> Message<'static> {
    Message::plain("tuf.kind.too_many_roles", "more roles were asked about the target than are at a time")
}

/// A repository hands out files, each signed, and a target is a file it is there for. It is said of the path of a target.
pub(crate) const fn kind_bad_path() -> Message<'static> {
    Message::plain("tuf.kind.bad_path", "its path has an empty part, a `.`, a `..` or a backslash")
}

/// A repository hands out files, each signed, and a target is a file it is there for. A role is who may sign which files, and the root says who has each. It is said of a target.
pub(crate) const fn kind_no_target() -> Message<'static> {
    Message::plain("tuf.kind.no_target", "no role that is trusted with the path lists it")
}

/// A repository hands out files, each signed, and a target is a file it is there for. It is said of a target. A hash is a short text by which something is known.
pub(crate) const fn kind_wrong_target() -> Message<'static> {
    Message::plain("tuf.kind.wrong_target", "its bytes are not of the length and the hashes it is listed with")
}

/// A repository hands out files, each signed, and a target is a file it is there for. It is said of one of its files. A hash is a short text by which something is known.
pub(crate) const fn kind_unknown_hash() -> Message<'static> {
    Message::plain("tuf.kind.unknown_hash", "it is listed with no hash that is computed here")
}

/// A repository hands out files, each signed, and a target is a file it is there for. The status is the number it answered with.
pub(crate) const fn kind_answered() -> Message<'static> {
    Message::plain("tuf.kind.answered", "the repository answered with a status that is no file")
}

/// A repository hands out files, each signed, and a target is a file it is there for.
pub(crate) const fn kind_unanswered() -> Message<'static> {
    Message::plain("tuf.kind.unanswered", "nothing answered")
}

/// A repository hands out files, each signed, and a target is a file it is there for. The store is where its files are kept.
pub(crate) const fn kind_store() -> Message<'static> {
    Message::plain("tuf.kind.store", "the store did not do what it was asked")
}

/// A repository hands out files, each signed, and a target is a file it is there for. A role is who may sign which files, and the root says who has each. It opens a sentence that says what is wrong with the file.
pub(crate) const fn file_root() -> Message<'static> {
    Message::plain("tuf.file.root", "the root")
}

/// A repository hands out files, each signed, and a target is a file it is there for. The timestamp says which snapshot is the latest. It opens a sentence that says what is wrong with the file.
pub(crate) const fn file_timestamp() -> Message<'static> {
    Message::plain("tuf.file.timestamp", "the timestamp")
}

/// A repository hands out files, each signed, and a target is a file it is there for. The snapshot says which targets files there are. It opens a sentence that says what is wrong with the file.
pub(crate) const fn file_snapshot() -> Message<'static> {
    Message::plain("tuf.file.snapshot", "the snapshot")
}

/// A repository hands out files, each signed, and a target is a file it is there for. It opens a sentence that says what is wrong with the file.
pub(crate) const fn file_targets() -> Message<'static> {
    Message::plain("tuf.file.targets", "the targets file")
}

/// A repository hands out files, each signed, and a target is a file it is there for. It is the targets file of somebody another one trusts. It opens a sentence that says what is wrong with the file.
pub(crate) const fn file_delegated() -> Message<'static> {
    Message::plain("tuf.file.delegated", "a delegated targets file")
}

/// A repository hands out files, each signed, and a target is a file it is there for. It opens a sentence that says what is wrong with the file.
pub(crate) const fn file_target() -> Message<'static> {
    Message::plain("tuf.file.target", "the target")
}

/// A repository hands out files, each signed, and a target is a file it is there for. The file is one of the messages under `file`. The fault is a message of its own.
pub(crate) fn of_file<'m>(file: &'m dyn Says, fault: &'m dyn Says) -> Message<'m> {
    let english = format!("{file}: {fault}");
    Message::new("tuf.of_file", english)
        .public("file", file.said())
        .public("fault", fault.said())
}

/// A repository hands out files, each signed, and a target is a file it is there for. The fault is a message of its own. The reason is one too.
pub(crate) fn because<'m>(fault: &'m dyn Says, reason: &'m dyn Says) -> Message<'m> {
    let english = format!("{fault}: {reason}");
    Message::new("tuf.because", english)
        .public("fault", fault.said())
        .public("reason", reason.said())
}

/// A repository hands out files, each signed, and a target is a file it is there for.
#[cfg(feature = "problem")]
pub(crate) const fn explained_means() -> Sentence<'static> {
    Sentence::plain("tuf.explained.means", "Nothing of it was taken, and what was trusted before is trusted still.")
}

/// A repository hands out files, each signed, and a target is a file it is there for.
#[cfg(feature = "problem")]
pub(crate) const fn explained_bad_url_what() -> Sentence<'static> {
    Sentence::plain("tuf.explained.bad_url.what", "The repository's address cannot be asked.")
}

/// A repository hands out files, each signed, and a target is a file it is there for.
#[cfg(feature = "problem")]
pub(crate) const fn explained_bad_url_todo() -> Sentence<'static> {
    Sentence::plain("tuf.explained.bad_url.todo", "Write it as `https://`, a host and any path, with no login, query or fragment.")
}

/// A repository hands out files, each signed, and a target is a file it is there for.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unanswered_what() -> Sentence<'static> {
    Sentence::plain("tuf.explained.unanswered.what", "The repository did not hand over a file.")
}

/// A repository hands out files, each signed, and a target is a file it is there for.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unanswered_todo() -> Sentence<'static> {
    Sentence::plain("tuf.explained.unanswered.todo", "Try again later, and check the repository's address where it goes on.")
}

/// A repository hands out files, each signed, and a target is a file it is there for.
#[cfg(feature = "problem")]
pub(crate) const fn explained_freeze_what() -> Sentence<'static> {
    Sentence::plain("tuf.explained.freeze.what", "The repository's files have expired.")
}

/// A repository hands out files, each signed, and a target is a file it is there for.
#[cfg(feature = "problem")]
pub(crate) const fn explained_freeze_todo() -> Sentence<'static> {
    Sentence::plain("tuf.explained.freeze.todo", "Check this machine's clock. Where it is right, whoever keeps the repository has not renewed it, or newer files are kept from this machine.")
}

/// A repository hands out files, each signed, and a target is a file it is there for. A role is who may sign which files, and the root says who has each.
#[cfg(feature = "problem")]
pub(crate) const fn explained_too_many_roots_what() -> Sentence<'static> {
    Sentence::plain("tuf.explained.too_many_roots.what", "The root this machine trusts is many roots behind.")
}

/// A repository hands out files, each signed, and a target is a file it is there for. A role is who may sign which files, and the root says who has each.
#[cfg(feature = "problem")]
pub(crate) const fn explained_too_many_roots_todo() -> Sentence<'static> {
    Sentence::plain("tuf.explained.too_many_roots.todo", "Renew again: those that were followed are kept, and it goes on from there.")
}

/// A repository hands out files, each signed, and a target is a file it is there for.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unverifiable_what() -> Sentence<'static> {
    Sentence::plain("tuf.explained.unverifiable.what", "A signature of the repository could not be checked.")
}

/// A repository hands out files, each signed, and a target is a file it is there for. A verifier is the part of the application that checks signatures.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unverifiable_todo() -> Sentence<'static> {
    Sentence::plain("tuf.explained.unverifiable.todo", "Hand in a verifier that checks the algorithm the detail names.")
}

/// A repository hands out files, each signed, and a target is a file it is there for.
#[cfg(feature = "problem")]
pub(crate) const fn explained_bad_path_what() -> Sentence<'static> {
    Sentence::plain("tuf.explained.bad_path.what", "The path is not one a target can have.")
}

/// A repository hands out files, each signed, and a target is a file it is there for.
#[cfg(feature = "problem")]
pub(crate) const fn explained_bad_path_todo() -> Sentence<'static> {
    Sentence::plain("tuf.explained.bad_path.todo", "Write it with a `/` between its parts, and none of them empty, `.` or `..`.")
}

/// A repository hands out files, each signed, and a target is a file it is there for.
#[cfg(feature = "problem")]
pub(crate) const fn explained_no_target_what() -> Sentence<'static> {
    Sentence::plain("tuf.explained.no_target.what", "The repository has no such target.")
}

/// A repository hands out files, each signed, and a target is a file it is there for.
#[cfg(feature = "problem")]
pub(crate) const fn explained_no_target_todo() -> Sentence<'static> {
    Sentence::plain("tuf.explained.no_target.todo", "Check the target's path.")
}

/// A repository hands out files, each signed, and a target is a file it is there for.
#[cfg(feature = "problem")]
pub(crate) const fn explained_too_large_what() -> Sentence<'static> {
    Sentence::plain("tuf.explained.too_large.what", "The repository has more than is read.")
}

/// A repository hands out files, each signed, and a target is a file it is there for.
#[cfg(feature = "problem")]
pub(crate) const fn explained_too_large_todo() -> Sentence<'static> {
    Sentence::plain("tuf.explained.too_large.todo", "Raise the limit where the repository is one you know to be that large.")
}

/// A repository hands out files, each signed, and a target is a file it is there for.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unread_what() -> Sentence<'static> {
    Sentence::plain("tuf.explained.unread.what", "The repository is not written as is read here.")
}

/// A repository hands out files, each signed, and a target is a file it is there for. A role is who may sign which files, and the root says who has each.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unread_todo() -> Sentence<'static> {
    Sentence::plain("tuf.explained.unread.todo", "Tell whoever keeps it, and take a later first root where the one handed in is refused.")
}

/// A repository hands out files, each signed, and a target is a file it is there for.
#[cfg(feature = "problem")]
pub(crate) const fn explained_untrusted_what() -> Sentence<'static> {
    Sentence::plain("tuf.explained.untrusted.what", "What the repository handed over is not what its keys signed last.")
}

/// A repository hands out files, each signed, and a target is a file it is there for.
#[cfg(feature = "problem")]
pub(crate) const fn explained_untrusted_todo() -> Sentence<'static> {
    Sentence::plain("tuf.explained.untrusted.todo", "Try again later. Where it goes on, do not use what it hands over, and tell whoever keeps it.")
}
