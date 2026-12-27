//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::Sentence;

/// The link is one the application made for one file, and holds a grant that lets a request read or write it.
///
/// `moth_files.refused.ungranted`
pub(crate) const fn refused_ungranted() -> Sentence<'static> {
    Sentence::plain("moth_files.refused.ungranted", "the request has no grant that lets it")
}

/// The upload is a file a request sends.
///
/// `moth_files.refused.too_large`
pub(crate) const fn refused_too_large() -> Sentence<'static> {
    Sentence::plain("moth_files.refused.too_large", "the upload is larger than it may be")
}

/// The upload is a file a request sends; its media type is such as image/png.
///
/// `moth_files.refused.media_type`
pub(crate) const fn refused_media_type() -> Sentence<'static> {
    Sentence::plain("moth_files.refused.media_type", "the upload was not sent as the media type it is held to")
}

/// The upload is a file a request sends; its checksum is a number made of its bytes.
///
/// `moth_files.refused.checksum`
pub(crate) const fn refused_checksum() -> Sentence<'static> {
    Sentence::plain("moth_files.refused.checksum", "the upload is not the bytes its checksum is of")
}

/// The files are uploads of several people at the same time.
///
/// `moth_files.refused.crowded`
pub(crate) const fn refused_crowded() -> Sentence<'static> {
    Sentence::plain("moth_files.refused.crowded", "too many files are being sent at once")
}

/// The disk or the bucket the file is kept in refused it.
///
/// `moth_files.refused.failed`
pub(crate) const fn refused_failed() -> Sentence<'static> {
    Sentence::plain("moth_files.refused.failed", "the file could not be read or written")
}

/// The link is one the application made for one file, and holds a grant that lets a request read or write it.
///
/// `moth_files.explained.ungranted.what`
pub(crate) const fn explained_ungranted_what() -> Sentence<'static> {
    Sentence::plain("moth_files.explained.ungranted.what", "The link does not let this request read or write the file.")
}

/// The link is one the application made for one file, and holds a grant that lets a request read or write it.
///
/// `moth_files.explained.ungranted.means`
pub(crate) const fn explained_ungranted_means() -> Sentence<'static> {
    Sentence::plain("moth_files.explained.ungranted.means", "Nothing was read or written.")
}

/// A method is how a request asks, such as GET or PUT.
///
/// `moth_files.explained.ungranted.todo`
pub(crate) const fn explained_ungranted_todo() -> Sentence<'static> {
    Sentence::plain("moth_files.explained.ungranted.todo", "Ask for a new link: one is for one file, one method and a short time.")
}

/// The link is one the application made for one file, and holds a grant that lets a request read or write it.
///
/// `moth_files.explained.upload.what`
pub(crate) const fn explained_upload_what() -> Sentence<'static> {
    Sentence::plain("moth_files.explained.upload.what", "The file is not the one its link is for.")
}

/// The file is an upload.
///
/// `moth_files.explained.upload.means`
pub(crate) const fn explained_upload_means() -> Sentence<'static> {
    Sentence::plain("moth_files.explained.upload.means", "It was not kept, and a file that was there is there still.")
}

/// Content-Type is the name of a header, and stays as it is.
///
/// `moth_files.explained.upload.todo`
pub(crate) const fn explained_upload_todo() -> Sentence<'static> {
    Sentence::plain("moth_files.explained.upload.todo", "Send the file the link was asked for, with the Content-Type it names.")
}

/// The files are uploads of several people at the same time.
///
/// `moth_files.explained.crowded.what`
pub(crate) const fn explained_crowded_what() -> Sentence<'static> {
    Sentence::plain("moth_files.explained.crowded.what", "Too many files are being sent at once.")
}

/// The file is an upload.
///
/// `moth_files.explained.crowded.means`
pub(crate) const fn explained_crowded_means() -> Sentence<'static> {
    Sentence::plain("moth_files.explained.crowded.means", "This one was not kept, and a file that was there is there still.")
}

/// The answer says in a header how long to wait.
///
/// `moth_files.explained.crowded.todo`
pub(crate) const fn explained_crowded_todo() -> Sentence<'static> {
    Sentence::plain("moth_files.explained.crowded.todo", "Send it again after the wait the answer names.")
}

/// The disk or the bucket the file is kept in refused it.
///
/// `moth_files.explained.failed.what`
pub(crate) const fn explained_failed_what() -> Sentence<'static> {
    Sentence::plain("moth_files.explained.failed.what", "The file could not be read or written.")
}

/// A file is written whole or not at all.
///
/// `moth_files.explained.failed.means`
pub(crate) const fn explained_failed_means() -> Sentence<'static> {
    Sentence::plain("moth_files.explained.failed.means", "The file at its place is whole: the one that was there, or the new one.")
}

/// The disk or the bucket the file is kept in refused it.
///
/// `moth_files.explained.failed.todo`
pub(crate) const fn explained_failed_todo() -> Sentence<'static> {
    Sentence::plain("moth_files.explained.failed.todo", "Try again later.")
}
