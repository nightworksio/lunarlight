//! Why an implementation of [`Files`](crate::Files) did not do what it was
//! asked.

use std::fmt;

use lunarlight_said::Message;
use lunarlight_secret::withheld::Quoted;

use crate::messages;
use crate::{Below, Place};

/// Why a call to the port was refused.
///
/// What tells them apart is what the caller does next. A link on the way is
/// somebody's attempt to reach a file elsewhere, and is reported rather than
/// tried again; a file too large is the caller's bound speaking; a directory
/// that is somebody else's or missing is the operator's to put right; a
/// platform that could not be reached is asked again later; and the rest is
/// the platform's.
///
/// What became of a write is told by three of them alone.
/// [`Unflushed`](Self::Unflushed) is one that was made,
/// [`Partial`](Self::Partial) one that was made in part, where the caller
/// asked for a file to be written over where it stands, and
/// [`Unavailable`](Self::Unavailable) one nobody can tell of. Any other left
/// the file that was there, or none, as it was.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum FilesErrorKind {
    /// A symbolic link, or something that is neither a plain file nor a
    /// directory, stands on the way or at the file's name, or the file has
    /// more names than the reader takes. Nothing was followed, read or
    /// written through it.
    Escaped,
    /// The file holds more bytes than the read's bound, or the directory
    /// more names than the listing's.
    TooLarge,
    /// A directory lies as many levels below the one listed as the listing
    /// goes, so what it holds would lie deeper. Nothing below it was read.
    TooDeep,
    /// The cursor a listing was asked to go on after is not one this
    /// listing gave: it was made for another kind of implementation, for
    /// another root, another directory or another depth, or its text was
    /// changed. Nothing was listed by it.
    BadCursor,
    /// What a listing is pinned to is gone: its pages are read at one
    /// state of the files, as a commit is, and the implementation holds
    /// that state no more. Nothing was listed, and the listing is started
    /// again to be read at the state there is.
    Expired,
    /// A directory on the way is somebody else's, and the write was asked
    /// to be in the writer's own.
    NotOwned,
    /// The root, a directory on the way that the call was not to make, or
    /// what a move was to take, is not there.
    Absent,
    /// The platform refused, in its own words: a permission, a full disk, a
    /// directory where the file would go. Asking again answers the same.
    Refused,
    /// The implementation cannot do what was asked in one step, and not in
    /// several either without a moment in which a file is lost or replaced.
    /// Nothing was changed, and asking again answers the same.
    Unsupported,
    /// The file being read a piece at a time was changed, replaced or taken
    /// away since it was opened, and the version it was opened as is there no
    /// more. No byte of another version was answered.
    Changed,
    /// The platform could not be reached, or answered that it could not now:
    /// a connection that failed, a store that was down or slowed the caller
    /// down, a call the system cut short. Asking again later may pass. A read
    /// changed nothing; a write so answered may have been made all the same.
    Unavailable,
    /// What was asked was done, and stands in its place whole, and the
    /// platform did not say that its directory reached the disk: it may not
    /// survive a power cut. A reader sees it, and asking for it again would
    /// find it there. Of a removal, what was taken away may stand there again
    /// after one; and a directory made on the way to a file is part of what was
    /// asked, so it is said of that too.
    Unflushed,
    /// A file written over where it stands was written in part, or whole and
    /// not flushed, so it may be neither the old file nor the new one. No
    /// write that lands whole is answered so.
    Partial,
}

impl FilesErrorKind {
    /// The kind's name, in `snake_case`: the same in every language,
    /// whatever the message is worded as.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Escaped => "escaped",
            Self::TooLarge => "too_large",
            Self::TooDeep => "too_deep",
            Self::BadCursor => "bad_cursor",
            Self::Expired => "expired",
            Self::NotOwned => "not_owned",
            Self::Absent => "absent",
            Self::Refused => "refused",
            Self::Unsupported => "unsupported",
            Self::Changed => "changed",
            Self::Unavailable => "unavailable",
            Self::Unflushed => "unflushed",
            Self::Partial => "partial",
        }
    }

    /// What the kind says.
    pub(crate) const fn message(self) -> Message<'static> {
        match self {
            Self::Escaped => messages::refused_escaped(),
            Self::TooLarge => messages::refused_too_large(),
            Self::TooDeep => messages::refused_too_deep(),
            Self::BadCursor => messages::refused_bad_cursor(),
            Self::Expired => messages::refused_expired(),
            Self::NotOwned => messages::refused_not_owned(),
            Self::Absent => messages::refused_absent(),
            Self::Refused => messages::refused_refused(),
            Self::Unsupported => messages::refused_unsupported(),
            Self::Changed => messages::refused_changed(),
            Self::Unavailable => messages::refused_unavailable(),
            Self::Unflushed => messages::refused_unflushed(),
            Self::Partial => messages::refused_partial(),
        }
    }
}

/// What more is known of a refusal: what the platform or a signer said, or
/// a message of this crate's own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Detail {
    Words(Quoted),
    Own(Message<'static>),
}

impl Detail {
    /// What was said, without any credential it quoted.
    pub(crate) fn words(detail: impl fmt::Display) -> Self {
        Self::Words(Quoted::new(detail))
    }

    /// It, in English; empty where nothing was said.
    pub(crate) fn as_str(&self) -> &str {
        match self {
            Self::Words(words) => words.as_str(),
            Self::Own(message) => message.english(),
        }
    }

    /// `refusal`, with this after it where it says anything.
    pub(crate) fn after(&self, refusal: Message<'static>) -> Message<'static> {
        match self {
            Self::Words(words) if words.as_str().is_empty() => refusal,
            Self::Words(words) => messages::with_words(&refusal, words.as_str()).into_owned(),
            Self::Own(message) => messages::with(&refusal, message).into_owned(),
        }
    }
}

/// The most bytes a read takes, as the detail of what holds more.
pub(crate) fn most_bytes(most: u64) -> Detail {
    Detail::Own(messages::detail_bytes(most))
}

/// A call to the port was refused.
///
/// It names the path, which holds no secret, and quotes the platform's words
/// as a [`Quoted`], so a credential that reached them is taken out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilesError {
    reason: FilesErrorKind,
    path: String,
    detail: Detail,
}

impl FilesError {
    /// `path` was refused for `reason`, the platform saying `detail`, which
    /// may be empty.
    #[must_use]
    pub fn new(reason: FilesErrorKind, path: &Below, detail: impl fmt::Display) -> Self {
        Self {
            reason,
            path: path.as_str().to_owned(),
            detail: Detail::words(detail),
        }
    }

    /// `place`, the root or a directory below it, was refused for `reason`,
    /// the platform saying `detail`, which may be empty. The root is named
    /// `.`.
    #[must_use]
    pub fn at(reason: FilesErrorKind, place: Place<'_>, detail: impl fmt::Display) -> Self {
        Self {
            reason,
            path: place.as_str().to_owned(),
            detail: Detail::words(detail),
        }
    }

    /// `path` was refused for `reason`, which `detail` says more of.
    pub(crate) fn told(reason: FilesErrorKind, path: &str, detail: Detail) -> Self {
        Self {
            reason,
            path: path.to_owned(),
            detail,
        }
    }

    /// `place` holds more than `most` names.
    #[must_use]
    pub fn too_many(place: Place<'_>, most: usize) -> Self {
        let detail = Detail::Own(messages::detail_names(most));
        Self::told(FilesErrorKind::TooLarge, place.as_str(), detail)
    }

    /// `path` refused as a file for the directory that stands at its name:
    /// the one refusal of every store that holds directories as names.
    #[must_use]
    pub fn directory_at(path: &Below) -> Self {
        Self::new(
            FilesErrorKind::Escaped,
            path,
            "a directory stands at its name",
        )
    }

    /// The directory `path` lies `depth` levels below the one listed, which
    /// is as deep as the listing goes, so its files would lie deeper.
    #[must_use]
    pub fn too_deep(path: &Below, depth: usize) -> Self {
        let detail = Detail::Own(messages::detail_levels(depth));
        Self::told(FilesErrorKind::TooDeep, path.as_str(), detail)
    }

    /// The cursor a listing of `place` was asked to go on after is not one
    /// it gave. Nothing of the cursor is quoted: it is a stranger's text.
    #[must_use]
    pub fn bad_cursor(place: Place<'_>) -> Self {
        Self::at(FilesErrorKind::BadCursor, place, "")
    }

    /// What the listing of `place` is pinned to is gone, so its next page
    /// cannot be read as the pages before were.
    #[must_use]
    pub fn expired(place: Place<'_>) -> Self {
        let detail = Detail::Own(messages::detail_again());
        Self::told(FilesErrorKind::Expired, place.as_str(), detail)
    }

    /// `path` holds more than `most` bytes.
    #[must_use]
    pub fn too_large(path: &Below, most: u64) -> Self {
        Self::told(FilesErrorKind::TooLarge, path.as_str(), most_bytes(most))
    }

    /// Why.
    #[must_use]
    pub const fn reason(&self) -> FilesErrorKind {
        self.reason
    }

    /// The error's kind, in `snake_case`: the name of its reason, as
    /// [`FilesErrorKind::name`] gives it.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.reason.name()
    }

    /// The path that was refused, below the implementation's root, or `.`
    /// for the root itself.
    #[must_use]
    pub fn path(&self) -> &str {
        &self.path
    }

    /// What the platform said, without any credential it quoted; empty
    /// where it said nothing.
    #[must_use]
    pub fn detail(&self) -> &str {
        self.detail.as_str()
    }
}

impl FilesError {
    fn message(&self) -> Message<'static> {
        let refusal = self.reason.message();
        let refusal = messages::at(&self.path, &refusal).into_owned();
        self.detail.after(refusal)
    }
}

lunarlight_said::says!(FilesError);

impl std::error::Error for FilesError {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ObjectsError;

    fn path() -> Below {
        Below::new("state/kept.json").unwrap()
    }

    #[test]
    fn an_error_names_the_path_its_reason_and_the_platforms_words() {
        let error = FilesError::new(FilesErrorKind::Refused, &path(), "Permission denied");
        assert_eq!(error.reason(), FilesErrorKind::Refused);
        assert_eq!(error.kind(), "refused");
        assert_eq!(error.path(), "state/kept.json");
        assert_eq!(error.detail(), "Permission denied");
        assert_eq!(
            error.to_string(),
            "state/kept.json: the platform refused: Permission denied"
        );
    }

    #[test]
    fn an_error_with_nothing_said_ends_at_its_reason() {
        let error = FilesError::new(FilesErrorKind::Escaped, &path(), "");
        assert_eq!(
            error.to_string(),
            "state/kept.json: a link or something other than a plain file stands on the way"
        );
    }

    #[test]
    fn a_file_too_large_names_the_bound() {
        let error = FilesError::too_large(&path(), 64);
        assert_eq!(error.kind(), "too_large");
        assert_eq!(error.detail(), "the read takes at most 64 bytes");
        assert_eq!(
            lunarlight_said::Says::said(&error).json(),
            r#"{"id":"files.with","arguments":{"refusal":{"id":"files.at","arguments":{"path":null,"refusal":{"id":"files.refused.too_large","arguments":{}}}},"detail":{"id":"files.detail.bytes","arguments":{"most":64}}}}"#
        );
        assert_eq!(
            FilesError::too_large(&path(), 1).detail(),
            "the read takes at most 1 byte"
        );
    }

    #[test]
    fn a_refusal_of_a_place_names_it_and_the_root_as_a_dot() {
        let below = path();
        let error = FilesError::at(FilesErrorKind::Escaped, Place::Below(&below), "a link");
        assert_eq!(
            error,
            FilesError::new(FilesErrorKind::Escaped, &below, "a link")
        );
        let root = FilesError::at(FilesErrorKind::Absent, Place::Root, "No such file");
        assert_eq!(root.reason(), FilesErrorKind::Absent);
        assert_eq!(root.path(), ".");
        assert_eq!(root.detail(), "No such file");
        assert_eq!(
            root.to_string(),
            ".: a directory on the way is not there: No such file"
        );
        assert_eq!(
            lunarlight_said::Says::said(&root).json(),
            r#"{"id":"files.with_words","arguments":{"refusal":{"id":"files.at","arguments":{"path":null,"refusal":{"id":"files.refused.absent","arguments":{}}}},"words":null}}"#
        );
    }

    #[test]
    fn a_directory_too_full_names_the_bound() {
        let error = FilesError::too_many(Place::Root, 64);
        assert_eq!(error.kind(), "too_large");
        assert_eq!(error.path(), ".");
        assert_eq!(error.detail(), "the listing takes at most 64 names");
        let below = path();
        let one = FilesError::too_many(Place::Below(&below), 1);
        assert_eq!(one.path(), "state/kept.json");
        assert_eq!(one.detail(), "the listing takes at most 1 name");
        assert_eq!(
            FilesError::too_many(Place::Root, 0).detail(),
            "the listing takes at most 0 names"
        );
    }

    #[test]
    fn a_directory_too_deep_names_how_deep_the_listing_goes() {
        let error = FilesError::too_deep(&path(), 2);
        assert_eq!(error.reason(), FilesErrorKind::TooDeep);
        assert_eq!(error.path(), "state/kept.json");
        assert_eq!(error.detail(), "the listing goes 2 levels deep");
        assert_eq!(
            FilesError::too_deep(&path(), 1).detail(),
            "the listing goes 1 level deep"
        );
        assert_eq!(
            FilesError::too_deep(&path(), 0).detail(),
            "the listing goes 0 levels deep"
        );
    }

    #[test]
    fn a_listing_whose_pin_is_gone_says_to_start_again() {
        let error = FilesError::expired(Place::Root);
        assert_eq!(error.reason(), FilesErrorKind::Expired);
        assert_eq!(
            error.to_string(),
            ".: what the listing is pinned to is gone: start the listing again"
        );
        assert_eq!(
            FilesError::expired(Place::Below(&path())).path(),
            path().as_str()
        );
    }

    #[test]
    fn a_cursor_refused_names_the_place_and_quotes_nothing() {
        let error = FilesError::bad_cursor(Place::Root);
        assert_eq!(error.reason(), FilesErrorKind::BadCursor);
        assert_eq!(
            error.to_string(),
            ".: the cursor is not one this listing gave"
        );
        let below = path();
        assert_eq!(
            FilesError::bad_cursor(Place::Below(&below)).path(),
            "state/kept.json"
        );
    }

    #[test]
    fn each_kind_has_its_name_and_its_words() {
        for (kind, name, said) in [
            (FilesErrorKind::Escaped, "escaped", "a link"),
            (
                FilesErrorKind::TooLarge,
                "too_large",
                "more than the read takes",
            ),
            (
                FilesErrorKind::TooDeep,
                "too_deep",
                "it lies deeper than the listing goes",
            ),
            (
                FilesErrorKind::BadCursor,
                "bad_cursor",
                "the cursor is not one this listing gave",
            ),
            (
                FilesErrorKind::Expired,
                "expired",
                "what the listing is pinned to is gone",
            ),
            (FilesErrorKind::NotOwned, "not_owned", "somebody else's"),
            (FilesErrorKind::Absent, "absent", "is not there"),
            (FilesErrorKind::Refused, "refused", "the platform refused"),
            (
                FilesErrorKind::Unsupported,
                "unsupported",
                "it cannot be done here in one step",
            ),
            (
                FilesErrorKind::Changed,
                "changed",
                "it is no longer the file that was opened",
            ),
            (
                FilesErrorKind::Unavailable,
                "unavailable",
                "could not be reached, or could not answer now",
            ),
            (
                FilesErrorKind::Unflushed,
                "unflushed",
                "it is in its place, and may not survive a power cut",
            ),
            (FilesErrorKind::Partial, "partial", "it was written in part"),
        ] {
            assert_eq!(kind.name(), name);
            let error = FilesError::new(kind, &path(), "");
            assert_eq!(error.kind(), name);
            assert!(error.to_string().contains(said), "{error}");
            let own = lunarlight_said::Says::said(&ObjectsError::new(kind, "")).json();
            assert_eq!(
                own,
                format!(r#"{{"id":"files.refused.{name}","arguments":{{}}}}"#)
            );
        }
    }

    #[test]
    fn a_credential_the_platform_quoted_is_taken_out() {
        let login = "hunter2-correct-horse-battery";
        let error = FilesError::new(
            FilesErrorKind::Refused,
            &path(),
            format_args!("https://ada:{login}@files.example refused"),
        );
        let said = format!("{error} {error:?}");
        assert!(!said.contains(login), "{said}");
    }
}
