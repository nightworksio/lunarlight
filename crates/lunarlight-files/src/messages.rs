//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-catalog`, and never by hand: a test fails
//! where the two differ.

use lunarlight_said::{Message, Says, Whole};
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// The path names a file below a directory, and a segment is a part of it between two slashes. The fault is a message of its own.
pub(crate) fn path_leaves(fault: &dyn Says) -> Message<'_> {
    let english = format!("the path leaves its directory: {fault}");
    Message::new("files.path.leaves", english)
        .public("fault", fault.said())
}

/// The path names a file below a directory, and a segment is a part of it between two slashes.
pub(crate) const fn path_empty() -> Message<'static> {
    Message::plain("files.path.empty", "the path names its directory itself, not a file below it")
}

/// The path names a file below a directory, and a segment is a part of it between two slashes. NUL is a character no name holds. The first segment is number 0.
pub(crate) fn path_nul(at: impl Into<Whole>) -> Message<'static> {
    let at: Whole = at.into();
    let english = format!("segment {at} of the path holds a NUL");
    Message::new("files.path.nul", english)
        .public("at", at)
}

/// The path names a file below a directory, and a segment is a part of it between two slashes. The first segment is number 0.
pub(crate) fn path_unportable(at: impl Into<Whole>) -> Message<'static> {
    let at: Whole = at.into();
    let english = format!("segment {at} of the path is not a name every file system takes");
    Message::new("files.path.unportable", english)
        .public("at", at)
}

/// It is said of a file or a directory the application asked for.
pub(crate) const fn refused_escaped() -> Message<'static> {
    Message::plain("files.refused.escaped", "a link or something other than a plain file stands on the way")
}

/// It is said of a file or a directory the application asked for.
pub(crate) const fn refused_too_large() -> Message<'static> {
    Message::plain("files.refused.too_large", "it holds more than the read takes")
}

/// It is said of a file or a directory the application asked for. A listing names the files below a directory.
pub(crate) const fn refused_too_deep() -> Message<'static> {
    Message::plain("files.refused.too_deep", "it lies deeper than the listing goes")
}

/// It is said of a file or a directory the application asked for. A listing names the files below a directory. A cursor says where a listing goes on.
pub(crate) const fn refused_bad_cursor() -> Message<'static> {
    Message::plain("files.refused.bad_cursor", "the cursor is not one this listing gave")
}

/// It is said of a file or a directory the application asked for. A listing names the files below a directory.
pub(crate) const fn refused_expired() -> Message<'static> {
    Message::plain("files.refused.expired", "what the listing is pinned to is gone")
}

/// It is said of a file or a directory the application asked for.
pub(crate) const fn refused_not_owned() -> Message<'static> {
    Message::plain("files.refused.not_owned", "a directory on the way is somebody else's")
}

/// It is said of a file or a directory the application asked for.
pub(crate) const fn refused_absent() -> Message<'static> {
    Message::plain("files.refused.absent", "a directory on the way is not there")
}

/// It is said of a file or a directory the application asked for. The platform is the system the application runs on, or the store it keeps files in.
pub(crate) const fn refused_refused() -> Message<'static> {
    Message::plain("files.refused.refused", "the platform refused")
}

/// It is said of a file or a directory the application asked for.
pub(crate) const fn refused_unsupported() -> Message<'static> {
    Message::plain("files.refused.unsupported", "it cannot be done here in one step")
}

/// It is said of a file or a directory the application asked for.
pub(crate) const fn refused_changed() -> Message<'static> {
    Message::plain("files.refused.changed", "it is no longer the file that was opened")
}

/// It is said of a file or a directory the application asked for. The platform is the system the application runs on, or the store it keeps files in.
pub(crate) const fn refused_unavailable() -> Message<'static> {
    Message::plain("files.refused.unavailable", "the platform could not be reached, or could not answer now")
}

/// It is said of a file or a directory the application asked for. A power cut is the machine losing its power.
pub(crate) const fn refused_unflushed() -> Message<'static> {
    Message::plain("files.refused.unflushed", "it is in its place, and may not survive a power cut")
}

/// It is said of a file the application wrote over where it stands.
pub(crate) const fn refused_partial() -> Message<'static> {
    Message::plain("files.refused.partial", "it was written in part, and may be neither the old file nor the new one")
}

/// It stands after what was refused, and says more of it. It is said of a file or a directory the application asked for. A listing names the files below a directory.
pub(crate) fn detail_names(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = if most.get() == 1 {
        format!("the listing takes at most {most} name")
    } else {
        format!("the listing takes at most {most} names")
    };
    Message::new("files.detail.names", english)
        .public("most", most)
}

/// It stands after what was refused, and says more of it. It is said of a file or a directory the application asked for. A listing names the files below a directory.
pub(crate) fn detail_levels(depth: impl Into<Whole>) -> Message<'static> {
    let depth: Whole = depth.into();
    let english = if depth.get() == 1 {
        format!("the listing goes {depth} level deep")
    } else {
        format!("the listing goes {depth} levels deep")
    };
    Message::new("files.detail.levels", english)
        .public("depth", depth)
}

/// It stands after what was refused, and says more of it.
pub(crate) fn detail_bytes(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = if most.get() == 1 {
        format!("the read takes at most {most} byte")
    } else {
        format!("the read takes at most {most} bytes")
    };
    Message::new("files.detail.bytes", english)
        .public("most", most)
}

/// It stands after what was refused, and says more of it. It is said of a file or a directory the application asked for. A listing names the files below a directory.
pub(crate) const fn detail_again() -> Message<'static> {
    Message::plain("files.detail.again", "start the listing again")
}

/// The refusal is one of the messages under `refused`.
pub(crate) fn at<'m>(path: &'m str, refusal: &'m dyn Says) -> Message<'m> {
    let english = format!("{path}: {refusal}");
    Message::new("files.at", english)
        .private("path", path)
        .public("refusal", refusal.said())
}

/// The refusal is one of the messages above, and the detail one of those under `detail`.
pub(crate) fn with<'m>(refusal: &'m dyn Says, detail: &'m dyn Says) -> Message<'m> {
    let english = format!("{refusal}: {detail}");
    Message::new("files.with", english)
        .public("refusal", refusal.said())
        .public("detail", detail.said())
}

/// The refusal is one of the messages above, and the words are the platform's or a signer's, in English.
pub(crate) fn with_words<'m>(refusal: &'m dyn Says, words: &'m str) -> Message<'m> {
    let english = format!("{refusal}: {words}");
    Message::new("files.with_words", english)
        .public("refusal", refusal.said())
        .private("words", words)
}

/// The link lets somebody read or write one file, for a while.
pub(crate) const fn link_bad_lifetime() -> Message<'static> {
    Message::plain("files.link.bad_lifetime", "a link holds for at least a second and at most seven days")
}

/// The link lets somebody read or write one file, for a while.
pub(crate) const fn link_bad_path() -> Message<'static> {
    Message::plain("files.link.bad_path", "the path is not a name the store takes in a link")
}

/// An upload is a file a client sends to a link made for it. A media type says what a file is, such as `image/png`.
pub(crate) const fn link_bad_media_type() -> Message<'static> {
    Message::plain("files.link.bad_media_type", "the media type of the upload is not one, such as `image/png`, in printable ASCII")
}

/// The link lets somebody read or write one file, for a while.
pub(crate) const fn link_refused() -> Message<'static> {
    Message::plain("files.link.refused", "the link cannot be signed")
}

/// A grant is what a link carries to prove that it may open a file.
#[cfg(feature = "grants")]
pub(crate) const fn grant_bad_key() -> Message<'static> {
    Message::plain("files.grant.bad_key", "a key that signs grants has at least 32 bytes")
}

/// A grant is what a link carries to prove that it may open a file.
#[cfg(feature = "grants")]
pub(crate) const fn grant_malformed() -> Message<'static> {
    Message::plain("files.grant.malformed", "the text is no grant")
}

/// A grant is what a link carries to prove that it may open a file.
#[cfg(feature = "grants")]
pub(crate) const fn grant_forged() -> Message<'static> {
    Message::plain("files.grant.forged", "the grant is not signed with this key")
}

/// A grant is what a link carries to prove that it may open a file. A route is an address of the application that serves files.
#[cfg(feature = "grants")]
pub(crate) const fn grant_other_route() -> Message<'static> {
    Message::plain("files.grant.other_route", "the grant is for another route")
}

/// A grant is what a link carries to prove that it may open a file.
#[cfg(feature = "grants")]
pub(crate) const fn grant_expired() -> Message<'static> {
    Message::plain("files.grant.expired", "the grant has expired")
}

/// A grant is what a link carries to prove that it may open a file. A method is reading or writing.
#[cfg(feature = "grants")]
pub(crate) const fn grant_other_method() -> Message<'static> {
    Message::plain("files.grant.other_method", "the grant is for another method")
}

/// A grant is what a link carries to prove that it may open a file.
#[cfg(feature = "grants")]
pub(crate) const fn grant_other_path() -> Message<'static> {
    Message::plain("files.grant.other_path", "the grant is for another file")
}

/// An upload is a file a client sends to a link made for it.
#[cfg(feature = "grants")]
pub(crate) const fn upload_too_large() -> Message<'static> {
    Message::plain("files.upload.too_large", "the upload is larger than it may be")
}

/// An upload is a file a client sends to a link made for it. A media type says what a file is, such as `image/png`.
#[cfg(feature = "grants")]
pub(crate) const fn upload_other_media_type() -> Message<'static> {
    Message::plain("files.upload.other_media_type", "the upload was not sent as the media type it is held to")
}

/// An upload is a file a client sends to a link made for it. A checksum is a short text by which a file is known.
#[cfg(feature = "grants")]
pub(crate) const fn upload_checksum() -> Message<'static> {
    Message::plain("files.upload.checksum", "the upload is not the bytes its checksum is of")
}

/// It is said of a file or a directory the application asked for.
#[cfg(feature = "problem")]
pub(crate) const fn explained_escaped_what() -> Sentence<'static> {
    Sentence::plain("files.explained.escaped.what", "A link, or something that is not a plain file, stands where a file was expected.")
}

/// It is said of a file or a directory the application asked for.
#[cfg(feature = "problem")]
pub(crate) const fn explained_escaped_means() -> Sentence<'static> {
    Sentence::plain("files.explained.escaped.means", "Nothing was read or written through it.")
}

/// It is said of a file or a directory the application asked for.
#[cfg(feature = "problem")]
pub(crate) const fn explained_escaped_todo() -> Sentence<'static> {
    Sentence::plain("files.explained.escaped.todo", "Look at who put it there, take it away, and try again.")
}

/// It is said of a file or a directory the application asked for.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unused() -> Sentence<'static> {
    Sentence::plain("files.explained.unused", "Nothing of it was used.")
}

/// It is said of a file or a directory the application asked for.
#[cfg(feature = "problem")]
pub(crate) const fn explained_too_large_what() -> Sentence<'static> {
    Sentence::plain("files.explained.too_large.what", "The file is larger than the program reads.")
}

/// It is said of a file or a directory the application asked for.
#[cfg(feature = "problem")]
pub(crate) const fn explained_too_large_todo() -> Sentence<'static> {
    Sentence::plain("files.explained.too_large.todo", "Check that it is the file the program expects, or make it smaller.")
}

/// It is said of a file or a directory the application asked for. A listing names the files below a directory.
#[cfg(feature = "problem")]
pub(crate) const fn explained_too_deep_what() -> Sentence<'static> {
    Sentence::plain("files.explained.too_deep.what", "A directory lies deeper than the listing goes.")
}

/// It is said of a file or a directory the application asked for. A listing names the files below a directory.
#[cfg(feature = "problem")]
pub(crate) const fn explained_too_deep_means() -> Sentence<'static> {
    Sentence::plain("files.explained.too_deep.means", "Nothing below it was listed.")
}

/// It is said of a file or a directory the application asked for. A listing names the files below a directory.
#[cfg(feature = "problem")]
pub(crate) const fn explained_too_deep_todo() -> Sentence<'static> {
    Sentence::plain("files.explained.too_deep.todo", "Check that it is the directory the program expects, or list it deeper.")
}

/// It is said of a file or a directory the application asked for. A listing names the files below a directory. A cursor says where a listing goes on.
#[cfg(feature = "problem")]
pub(crate) const fn explained_bad_cursor_what() -> Sentence<'static> {
    Sentence::plain("files.explained.bad_cursor.what", "The cursor is not one this listing gave.")
}

/// It is said of a file or a directory the application asked for. A listing names the files below a directory. A cursor says where a listing goes on.
#[cfg(feature = "problem")]
pub(crate) const fn explained_bad_cursor_means() -> Sentence<'static> {
    Sentence::plain("files.explained.bad_cursor.means", "Nothing was listed by it.")
}

/// It is said of a file or a directory the application asked for. A listing names the files below a directory. A cursor says where a listing goes on.
#[cfg(feature = "problem")]
pub(crate) const fn explained_bad_cursor_todo() -> Sentence<'static> {
    Sentence::plain("files.explained.bad_cursor.todo", "Go on after a cursor as it was answered, or start the listing again.")
}

/// It is said of a file or a directory the application asked for. A listing names the files below a directory.
#[cfg(feature = "problem")]
pub(crate) const fn explained_expired_what() -> Sentence<'static> {
    Sentence::plain("files.explained.expired.what", "What the listing was read at is gone.")
}

/// It is said of a file or a directory the application asked for. A listing names the files below a directory. A cursor says where a listing goes on.
#[cfg(feature = "problem")]
pub(crate) const fn explained_expired_means() -> Sentence<'static> {
    Sentence::plain("files.explained.expired.means", "Nothing was listed by the cursor.")
}

/// It is said of a file or a directory the application asked for. A listing names the files below a directory.
#[cfg(feature = "problem")]
pub(crate) const fn explained_expired_todo() -> Sentence<'static> {
    Sentence::plain("files.explained.expired.todo", "Start the listing again.")
}

/// It is said of a file or a directory the application asked for.
#[cfg(feature = "problem")]
pub(crate) const fn explained_not_owned_what() -> Sentence<'static> {
    Sentence::plain("files.explained.not_owned.what", "A directory on the way belongs to another user.")
}

/// It is said of a file or a directory the application asked for.
#[cfg(feature = "problem")]
pub(crate) const fn explained_not_owned_means() -> Sentence<'static> {
    Sentence::plain("files.explained.not_owned.means", "Nothing was written there.")
}

/// It is said of a file or a directory the application asked for.
#[cfg(feature = "problem")]
pub(crate) const fn explained_not_owned_todo() -> Sentence<'static> {
    Sentence::plain("files.explained.not_owned.todo", "Give the directory to the user the program runs as, or keep its files elsewhere.")
}

/// It is said of a file or a directory the application asked for.
#[cfg(feature = "problem")]
pub(crate) const fn explained_absent_what() -> Sentence<'static> {
    Sentence::plain("files.explained.absent.what", "A directory the file belongs in is not there.")
}

/// It is said of a file or a directory the application asked for.
#[cfg(feature = "problem")]
pub(crate) const fn explained_absent_means() -> Sentence<'static> {
    Sentence::plain("files.explained.absent.means", "Nothing was written.")
}

/// It is said of a file or a directory the application asked for.
#[cfg(feature = "problem")]
pub(crate) const fn explained_absent_todo() -> Sentence<'static> {
    Sentence::plain("files.explained.absent.todo", "Make the directory, or point the program at the one it should use.")
}

/// It is said of a file or a directory the application asked for.
#[cfg(feature = "problem")]
pub(crate) const fn explained_refused_what() -> Sentence<'static> {
    Sentence::plain("files.explained.refused.what", "The system refused to read or write the file.")
}

/// It is said of a file or a directory the application asked for.
#[cfg(feature = "problem")]
pub(crate) const fn explained_refused_means() -> Sentence<'static> {
    Sentence::plain("files.explained.refused.means", "The file is as it was.")
}

/// It is said of a file or a directory the application asked for.
#[cfg(feature = "problem")]
pub(crate) const fn explained_refused_todo() -> Sentence<'static> {
    Sentence::plain("files.explained.refused.todo", "Read why below: a permission, a full disk or a directory in the way.")
}

/// It is said of a file or a directory the application asked for.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unsupported_what() -> Sentence<'static> {
    Sentence::plain("files.explained.unsupported.what", "The place the files are kept cannot do this in one step.")
}

/// It is said of a file or a directory the application asked for.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unsupported_todo() -> Sentence<'static> {
    Sentence::plain("files.explained.unsupported.todo", "Keep these files where it can be done, such as a directory of a disk.")
}

/// It is said of a file or a directory the application asked for.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unchanged() -> Sentence<'static> {
    Sentence::plain("files.explained.unchanged", "Nothing was changed.")
}

/// It is said of a file or a directory the application asked for.
#[cfg(feature = "problem")]
pub(crate) const fn explained_changed_what() -> Sentence<'static> {
    Sentence::plain("files.explained.changed.what", "The file was changed or replaced while it was being read.")
}

/// It is said of a file or a directory the application asked for.
#[cfg(feature = "problem")]
pub(crate) const fn explained_changed_means() -> Sentence<'static> {
    Sentence::plain("files.explained.changed.means", "What was read is the start of the old file, and nothing of the new one was.")
}

/// It is said of a file or a directory the application asked for.
#[cfg(feature = "problem")]
pub(crate) const fn explained_changed_todo() -> Sentence<'static> {
    Sentence::plain("files.explained.changed.todo", "Read it again from its start.")
}

/// It is said of a file or a directory the application asked for.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unavailable_what() -> Sentence<'static> {
    Sentence::plain("files.explained.unavailable.what", "The place the files are kept could not be reached, or could not answer now.")
}

/// It is said of a file or a directory the application asked for.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unavailable_means() -> Sentence<'static> {
    Sentence::plain("files.explained.unavailable.means", "A read changed nothing, and a write may have been made all the same.")
}

/// It is said of a file or a directory the application asked for.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unavailable_todo() -> Sentence<'static> {
    Sentence::plain("files.explained.unavailable.todo", "Ask again in a while.")
}

/// It is said of a file or a directory the application asked for.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unflushed_what() -> Sentence<'static> {
    Sentence::plain("files.explained.unflushed.what", "The file is in its place, and the system could not say that it reached the disk.")
}

/// It is said of a file or a directory the application asked for. A power cut is the machine losing its power.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unflushed_means() -> Sentence<'static> {
    Sentence::plain("files.explained.unflushed.means", "It is read as it was written, and a power cut may still undo that.")
}

/// It is said of a file or a directory the application asked for.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unflushed_todo() -> Sentence<'static> {
    Sentence::plain("files.explained.unflushed.todo", "Look at the disk the files are kept on, and write it again once the disk is well.")
}

/// It is said of a file the application wrote over where it stands.
#[cfg(feature = "problem")]
pub(crate) const fn explained_partial_what() -> Sentence<'static> {
    Sentence::plain("files.explained.partial.what", "The file was written over where it stands, and the system stopped half way.")
}

/// It is said of a file the application wrote over where it stands.
#[cfg(feature = "problem")]
pub(crate) const fn explained_partial_means() -> Sentence<'static> {
    Sentence::plain("files.explained.partial.means", "It may hold part of what was written and part of what was there.")
}

/// It is said of a file the application wrote over where it stands.
#[cfg(feature = "problem")]
pub(crate) const fn explained_partial_todo() -> Sentence<'static> {
    Sentence::plain("files.explained.partial.todo", "Write the whole of it again, or put a copy of it back.")
}

/// An object is a file of a store that keeps files by name.
#[cfg(feature = "problem")]
pub(crate) const fn explained_object_too_large_what() -> Sentence<'static> {
    Sentence::plain("files.explained.object.too_large.what", "The object is larger than the program reads.")
}

/// An object is a file of a store that keeps files by name.
#[cfg(feature = "problem")]
pub(crate) const fn explained_object_too_large_todo() -> Sentence<'static> {
    Sentence::plain("files.explained.object.too_large.todo", "Check that it is the object the program expects, or make it smaller.")
}

/// An object is a file of a store that keeps files by name.
#[cfg(feature = "problem")]
pub(crate) const fn explained_object_unsupported_what() -> Sentence<'static> {
    Sentence::plain("files.explained.object.unsupported.what", "The store cannot do this in one step.")
}

/// An object is a file of a store that keeps files by name.
#[cfg(feature = "problem")]
pub(crate) const fn explained_object_unsupported_todo() -> Sentence<'static> {
    Sentence::plain("files.explained.object.unsupported.todo", "Keep these objects in a store that can.")
}

/// An object is a file of a store that keeps files by name.
#[cfg(feature = "problem")]
pub(crate) const fn explained_object_changed_what() -> Sentence<'static> {
    Sentence::plain("files.explained.object.changed.what", "The object was replaced or taken away while it was being read.")
}

/// An object is a file of a store that keeps files by name.
#[cfg(feature = "problem")]
pub(crate) const fn explained_object_changed_means() -> Sentence<'static> {
    Sentence::plain("files.explained.object.changed.means", "What was read is the start of the old object, and nothing of the new one was.")
}

/// An object is a file of a store that keeps files by name.
#[cfg(feature = "problem")]
pub(crate) const fn explained_object_refused_what() -> Sentence<'static> {
    Sentence::plain("files.explained.object.refused.what", "The store refused to read or write the object.")
}

/// An object is a file of a store that keeps files by name.
#[cfg(feature = "problem")]
pub(crate) const fn explained_object_refused_means() -> Sentence<'static> {
    Sentence::plain("files.explained.object.refused.means", "The object is as it was.")
}

/// An object is a file of a store that keeps files by name. A bucket is where a store keeps objects together.
#[cfg(feature = "problem")]
pub(crate) const fn explained_object_refused_todo() -> Sentence<'static> {
    Sentence::plain("files.explained.object.refused.todo", "Read why below: a permission, a bucket that is not there or a store that could not be reached.")
}

/// The link lets somebody read or write one file, for a while.
#[cfg(feature = "problem")]
pub(crate) const fn explained_link_means() -> Sentence<'static> {
    Sentence::plain("files.explained.link.means", "No link was made.")
}

/// The link lets somebody read or write one file, for a while.
#[cfg(feature = "problem")]
pub(crate) const fn explained_link_lifetime_what() -> Sentence<'static> {
    Sentence::plain("files.explained.link.lifetime.what", "A link is asked to hold for a time no link does.")
}

/// The link lets somebody read or write one file, for a while.
#[cfg(feature = "problem")]
pub(crate) const fn explained_link_lifetime_todo() -> Sentence<'static> {
    Sentence::plain("files.explained.link.lifetime.todo", "Ask for one that holds for at least a second and at most seven days.")
}

/// The link lets somebody read or write one file, for a while.
#[cfg(feature = "problem")]
pub(crate) const fn explained_link_path_what() -> Sentence<'static> {
    Sentence::plain("files.explained.link.path.what", "The file is named in a way a link cannot carry.")
}

/// The link lets somebody read or write one file, for a while. The sign `$` with a brace after it stands for something else in a link.
#[cfg(feature = "problem")]
pub(crate) const fn explained_link_path_todo() -> Sentence<'static> {
    Sentence::plain("files.explained.link.path.todo", "Name the file by a shorter path, without `${` in it.")
}

/// An upload is a file a client sends to a link made for it. A media type says what a file is, such as `image/png`.
#[cfg(feature = "problem")]
pub(crate) const fn explained_link_media_type_what() -> Sentence<'static> {
    Sentence::plain("files.explained.link.media_type.what", "The media type an upload is held to is not one.")
}

/// An upload is a file a client sends to a link made for it. `Content-Type` is the header that says what a file is.
#[cfg(feature = "problem")]
pub(crate) const fn explained_link_media_type_todo() -> Sentence<'static> {
    Sentence::plain("files.explained.link.media_type.todo", "Name one as a Content-Type writes it, such as image/png.")
}

/// The link lets somebody read or write one file, for a while.
#[cfg(feature = "problem")]
pub(crate) const fn explained_link_refused_what() -> Sentence<'static> {
    Sentence::plain("files.explained.link.refused.what", "The link to the file cannot be signed.")
}

/// The link lets somebody read or write one file, for a while. A key signs the link, and can be bound to the only hosts it is used for.
#[cfg(feature = "problem")]
pub(crate) const fn explained_link_refused_todo() -> Sentence<'static> {
    Sentence::plain("files.explained.link.refused.todo", "Read why below: the store's address, or the hosts its key is bound to.")
}

/// A grant is what a link carries to prove that it may open a file.
#[cfg(all(feature = "problem", feature = "grants"))]
pub(crate) const fn explained_grant_key_what() -> Sentence<'static> {
    Sentence::plain("files.explained.grant.key.what", "The key that signs the links to files is too short.")
}

/// A grant is what a link carries to prove that it may open a file.
#[cfg(all(feature = "problem", feature = "grants"))]
pub(crate) const fn explained_grant_key_means() -> Sentence<'static> {
    Sentence::plain("files.explained.grant.key.means", "No link is made or taken.")
}

/// A grant is what a link carries to prove that it may open a file.
#[cfg(all(feature = "problem", feature = "grants"))]
pub(crate) const fn explained_grant_key_todo() -> Sentence<'static> {
    Sentence::plain("files.explained.grant.key.todo", "Set a key of at least 32 random bytes.")
}

/// The link lets somebody read or write one file, for a while.
#[cfg(all(feature = "problem", feature = "grants"))]
pub(crate) const fn explained_grant_other_what() -> Sentence<'static> {
    Sentence::plain("files.explained.grant.other.what", "The link does not open this file.")
}

/// The link lets somebody read or write one file, for a while.
#[cfg(all(feature = "problem", feature = "grants"))]
pub(crate) const fn explained_grant_other_todo() -> Sentence<'static> {
    Sentence::plain("files.explained.grant.other.todo", "Ask for a new link, and use it as it is before it expires.")
}

/// It is said of a file or a directory the application asked for.
#[cfg(feature = "problem")]
pub(crate) const fn explained_untouched() -> Sentence<'static> {
    Sentence::plain("files.explained.untouched", "Nothing was read or written.")
}

/// An upload is a file a client sends to a link made for it.
#[cfg(all(feature = "problem", feature = "grants"))]
pub(crate) const fn explained_upload_what() -> Sentence<'static> {
    Sentence::plain("files.explained.upload.what", "The upload is not what its link was made for.")
}

/// An upload is a file a client sends to a link made for it.
#[cfg(all(feature = "problem", feature = "grants"))]
pub(crate) const fn explained_upload_todo() -> Sentence<'static> {
    Sentence::plain("files.explained.upload.todo", "Send the file the link was asked for, as the media type it was asked for.")
}

/// The path names a file below a directory, and a segment is a part of it between two slashes.
#[cfg(feature = "problem")]
pub(crate) const fn explained_path_what() -> Sentence<'static> {
    Sentence::plain("files.explained.path.what", "A path does not name a file below its directory.")
}

/// The path names a file below a directory, and a segment is a part of it between two slashes.
#[cfg(feature = "problem")]
pub(crate) const fn explained_path_todo() -> Sentence<'static> {
    Sentence::plain("files.explained.path.todo", "Name the file by a relative path, parted by `/`, with no `..` in it.")
}
