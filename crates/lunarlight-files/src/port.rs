//! The port a program reaches its files through.

use std::time::SystemTime;

use crate::{Below, Cursor, Entry, FilesError, Kept, Place, Walk, Walked};

lunarlight_port::port! {
    /// Files below one directory, the implementation's root.
    ///
    /// Every path is a [`Below`], so none climbs out by its text, and an
    /// implementation walks it one segment at a time and follows no
    /// symbolic link on the way or at the file's name, so none climbs out
    /// through what the file system holds either. The root itself is the
    /// caller's to trust: it is reached as the caller named it.
    ///
    /// A write lands whole or not at all: a reader sees the old file or the
    /// new one, never part of either, and a write that fails leaves the old
    /// file as it was. A file made only where none is, and a move, are one
    /// step each: of two callers at once one wins, and neither loses a
    /// file.
    ///
    /// What an implementation cannot do so that nothing is replaced and no
    /// file is lost it refuses as [`FilesErrorKind::Unsupported`]. One that
    /// takes several steps for a call refuses to replace in the first of
    /// them, and says what a reader sees between two of them and what a
    /// crash there leaves.
    ///
    /// A reference to an implementation, a `Box` of one and an `Arc` of one
    /// are each one, and so is a `dyn DynFiles`, so code generic over
    /// `Files` takes any of them with no wrapper type between.
    ///
    /// [`FilesErrorKind::Unsupported`]: crate::FilesErrorKind::Unsupported
    pub trait Files: Sync {
        /// What `path` holds, where it is a plain file of at most `most`
        /// bytes; nothing where it, or a directory on the way, is not
        /// there.
        ///
        /// # Errors
        ///
        /// [`FilesErrorKind::Escaped`](crate::FilesErrorKind::Escaped) where
        /// a link or something other than a plain file stands on the way or
        /// at its name, [`FilesErrorKind::TooLarge`](crate::FilesErrorKind::TooLarge)
        /// where it holds more than `most`, and the platform's refusal
        /// otherwise.
        fn read(
            &self,
            path: &Below,
            most: u64,
        ) -> impl Future<Output = Result<Option<Vec<u8>>, FilesError>> + Send => read_boxed;

        /// Puts `contents` at `path`, whole, made as `kept` says, in place
        /// of whatever file was there.
        ///
        /// The bytes go to a new file beside it, which is flushed to the
        /// disk and renamed over it, and the directory is flushed in turn
        /// where the platform can, as is each in which a directory was made
        /// on the way, so the rename survives a crash. A link
        /// standing at its name is replaced and not followed.
        ///
        /// # Errors
        ///
        /// Where a step on the way is a link or not a directory, is
        /// somebody else's and `kept` asks for the writer's own, or is
        /// missing and `kept` makes none, or the platform refuses the write
        /// or the rename: the old file is as it was then.
        /// [`FilesErrorKind::Unflushed`](crate::FilesErrorKind::Unflushed)
        /// where the rename was made and the directory was not flushed: the
        /// new file is in place, and may not survive a power cut.
        fn write(
            &self,
            path: &Below,
            contents: Vec<u8>,
            kept: Kept,
        ) -> impl Future<Output = Result<(), FilesError>> + Send => write_boxed;

        /// Takes away the file at `path`, and answers whether one was there.
        /// A link at its name is taken away itself, and what it points at is
        /// left as it is.
        ///
        /// # Errors
        ///
        /// Where a step on the way is a link or not a directory, or the
        /// platform refuses the removal, as it does a directory's; and
        /// [`FilesErrorKind::Unflushed`](crate::FilesErrorKind::Unflushed)
        /// where the file is gone and its directory was not flushed, so a
        /// power cut may bring it back. Asked again then, it answers
        /// `false`.
        fn remove(&self, path: &Below) -> impl Future<Output = Result<bool, FilesError>> + Send => remove_boxed;

        /// Puts `contents` at `path`, whole, made as `kept` says, only
        /// where nothing stands there, and answers whether it did.
        ///
        /// Whether something stands there is decided in the step that takes
        /// the name, never by a look before it, so of two callers that ask
        /// at once one is answered `true`. Whatever stands at the name, a
        /// link among it, is left as it is and answered `false`. A reader
        /// sees no file or the whole one, or an empty one for a moment where
        /// the implementation says that its name is taken first, which
        /// [`Kept::named_whole`] refuses.
        ///
        /// # Errors
        ///
        /// As [`write`](Self::write) is refused, on the way to the file and
        /// after it, and [`FilesErrorKind::Unsupported`] where the
        /// implementation has no step that refuses what is already there.
        /// Asked again after [`FilesErrorKind::Unflushed`], it answers
        /// `false`: the file it made is there.
        ///
        /// [`FilesErrorKind::Unsupported`]: crate::FilesErrorKind::Unsupported
        /// [`FilesErrorKind::Unflushed`]: crate::FilesErrorKind::Unflushed
        fn create(
            &self,
            path: &Below,
            contents: Vec<u8>,
            kept: Kept,
        ) -> impl Future<Output = Result<bool, FilesError>> + Send => create_boxed;

        /// Moves the file or the directory at `from` to `to`, only where
        /// nothing stands at `to`, and answers whether it did. The
        /// directories missing on the way to `to` are made as `kept` says;
        /// what is moved keeps the mode it has.
        ///
        /// At every moment what is moved stands at one of the two names at
        /// the least, whole, and whatever stands at `to` is left as it is
        /// and answered `false`. Where the implementation has a move that is
        /// one step it is at one of them alone; where it has none, the
        /// implementation says what a crash leaves.
        ///
        /// # Errors
        ///
        /// [`FilesErrorKind::Absent`] where nothing stands at `from`,
        /// [`FilesErrorKind::Escaped`] where a link, or something that is
        /// neither a plain file nor a directory, stands at `from` or on the
        /// way to either name, as [`write`](Self::write) is refused on the
        /// way to `to`, [`FilesErrorKind::Refused`] where `to` lies below
        /// `from`, as a directory is not moved into itself,
        /// [`FilesErrorKind::Unflushed`] where it is moved and
        /// a directory was not flushed, and
        /// [`FilesErrorKind::Unsupported`] where the implementation has no
        /// move that refuses to replace.
        ///
        /// [`FilesErrorKind::Unflushed`]: crate::FilesErrorKind::Unflushed
        /// [`FilesErrorKind::Absent`]: crate::FilesErrorKind::Absent
        /// [`FilesErrorKind::Escaped`]: crate::FilesErrorKind::Escaped
        /// [`FilesErrorKind::Refused`]: crate::FilesErrorKind::Refused
        /// [`FilesErrorKind::Unsupported`]: crate::FilesErrorKind::Unsupported
        fn rename(
            &self,
            from: &Below,
            to: &Below,
            kept: Kept,
        ) -> impl Future<Output = Result<bool, FilesError>> + Send => rename_boxed;

        /// Whether a plain file or a directory stands at `path`, read
        /// without reading what it holds; `false` where nothing does, or a
        /// directory on the way is not there.
        ///
        /// # Errors
        ///
        /// [`FilesErrorKind::Escaped`] where a link, or something that is
        /// neither a plain file nor a directory, stands at its name or on
        /// the way, and the platform's refusal otherwise.
        ///
        /// [`FilesErrorKind::Escaped`]: crate::FilesErrorKind::Escaped
        fn exists(&self, path: &Below) -> impl Future<Output = Result<bool, FilesError>> + Send => exists_boxed;

        /// Makes the directory `path`, with the mode `kept` gives a
        /// directory, and answers whether it did: `false` where a directory
        /// already stands there, which is left as it is. The directories
        /// missing on the way are made where `kept` says so.
        ///
        /// # Errors
        ///
        /// [`FilesErrorKind::Escaped`] where a file or a link stands at its
        /// name, and as [`write`](Self::write) is refused on the way and
        /// where it was not flushed.
        ///
        /// [`FilesErrorKind::Escaped`]: crate::FilesErrorKind::Escaped
        fn make_directory(
            &self,
            path: &Below,
            kept: Kept,
        ) -> impl Future<Output = Result<bool, FilesError>> + Send => make_directory_boxed;

        /// Takes away the directory at `path` where it holds nothing, and
        /// answers whether one was there: `false` where nothing stands
        /// there, or a directory on the way is not there.
        ///
        /// A file written into it meanwhile is never lost: either the
        /// directory is taken away first and the write finds no directory,
        /// or the file keeps the directory there. A link at its name is
        /// neither taken away nor followed, so a directory is taken away
        /// only at its own name below the root, and never the root itself,
        /// which no [`Below`] names.
        ///
        /// It is the counterpart of [`make_directory`](Self::make_directory),
        /// for a caller that tidies away what it made once it is spent. An
        /// implementation that has no such step refuses it as
        /// [`FilesErrorKind::Unsupported`], with nothing changed, and that
        /// is what one answers that says nothing of it.
        ///
        /// # Errors
        ///
        /// [`FilesErrorKind::Refused`] where it holds anything, a hidden
        /// file a write left among it, [`FilesErrorKind::Escaped`] where a
        /// file or a link stands at its name, as [`remove`](Self::remove)
        /// is refused on the way and where it was not flushed, and [`FilesErrorKind::Unsupported`] where
        /// the implementation takes no directory away.
        ///
        /// [`FilesErrorKind::Refused`]: crate::FilesErrorKind::Refused
        /// [`FilesErrorKind::Escaped`]: crate::FilesErrorKind::Escaped
        /// [`FilesErrorKind::Unsupported`]: crate::FilesErrorKind::Unsupported
        fn remove_directory(
            &self,
            path: &Below,
        ) -> impl Future<Output = Result<bool, FilesError>> + Send => remove_directory_boxed {
            std::future::ready(Err(FilesError::new(
                crate::FilesErrorKind::Unsupported,
                path,
                "the implementation takes no directory away",
            )))
        }

        /// The names in `directory` and what stands at each, sorted by
        /// name, where it holds at most `most`; nothing where it, or a
        /// directory on the way, is not there.
        ///
        /// Nothing in it is opened or followed: a link, a pipe or a device
        /// is listed as [`EntryKind::Other`](crate::EntryKind::Other). A
        /// name is listed as the directory holds it, a file another write
        /// is still making under its hidden name among them.
        ///
        /// # Errors
        ///
        /// [`FilesErrorKind::TooLarge`] where it holds more than `most`
        /// names, [`FilesErrorKind::Escaped`] where it is no directory or a
        /// link stands on the way, [`FilesErrorKind::Unsupported`] where
        /// the implementation lists nothing, and the platform's refusal
        /// otherwise, as it refuses a name that is no text unless the
        /// implementation was told to do otherwise with one.
        ///
        /// [`FilesErrorKind::TooLarge`]: crate::FilesErrorKind::TooLarge
        /// [`FilesErrorKind::Escaped`]: crate::FilesErrorKind::Escaped
        /// [`FilesErrorKind::Unsupported`]: crate::FilesErrorKind::Unsupported
        fn list(
            &self,
            directory: Place<'_>,
            most: usize,
        ) -> impl Future<Output = Result<Option<Vec<Entry>>, FilesError>> + Send => list_boxed;

        /// The files below `directory`, a page of them: those of the
        /// directory itself where `walk` is
        /// [`shallow`](crate::Walk::shallow), and of every directory below
        /// it too where it is [`deep`](crate::Walk::deep). Nothing where
        /// the directory, or one on the way, is not there.
        ///
        /// Each file is named by its path from the root, a [`Below`] that
        /// is read as it is, and the files come in the order of the bytes
        /// of their paths, over all the pages. `after` is where the page
        /// begins: [`Cursor::start`](crate::Cursor::start), or the cursor
        /// the page before answered. A listing is done where a page
        /// answers no cursor, and a page that answers one names a file.
        ///
        /// Nothing is opened or followed: a link, a pipe or a device is
        /// named as [`EntryKind::Other`](crate::EntryKind::Other), and a
        /// link to a directory is named so and never gone into. A
        /// directory is the way to its files and is not named, and a name
        /// that no [`Below`] writes is left out, as no call reaches it. A
        /// directory whose name the walk
        /// [passes over](crate::Walk::passing_over), or its
        /// [rule](crate::Walk::passing_over_by) does, is not gone into
        /// either, and none of its files is named.
        ///
        /// The pages are read one call at a time, and what is written
        /// between two of them is named or not by where its path sorts: a
        /// listing is of no one moment, unless the implementation pins it
        /// to one, as a branch's files pin the commit they are read at.
        ///
        /// # Errors
        ///
        /// [`FilesErrorKind::BadCursor`] where `after` is not a cursor this
        /// listing gave, of this directory below this root,
        /// [`FilesErrorKind::Expired`] where what the listing is pinned to
        /// is gone, [`FilesErrorKind::TooDeep`] where a directory lies
        /// as many levels below `directory` as `walk` goes,
        /// [`FilesErrorKind::TooLarge`] where the listing names more files
        /// than `walk` takes in all, or the implementation would read more
        /// than twice as many names in one call,
        /// [`FilesErrorKind::Escaped`] where
        /// `directory` is no directory or a link stands on the way,
        /// [`FilesErrorKind::Unsupported`] where the implementation lists
        /// nothing, and the platform's refusal otherwise.
        ///
        /// [`FilesErrorKind::BadCursor`]: crate::FilesErrorKind::BadCursor
        /// [`FilesErrorKind::Expired`]: crate::FilesErrorKind::Expired
        /// [`FilesErrorKind::TooDeep`]: crate::FilesErrorKind::TooDeep
        /// [`FilesErrorKind::TooLarge`]: crate::FilesErrorKind::TooLarge
        /// [`FilesErrorKind::Escaped`]: crate::FilesErrorKind::Escaped
        /// [`FilesErrorKind::Unsupported`]: crate::FilesErrorKind::Unsupported
        fn walk(
            &self,
            directory: Place<'_>,
            walk: Walk<'_>,
            after: &Cursor,
        ) -> impl Future<Output = Result<Option<Walked>, FilesError>> + Send => walk_boxed;

        /// When the plain file or the directory at `path` was last
        /// changed, as the platform tells it; nothing where nothing stands
        /// there, or a directory on the way is not there.
        ///
        /// # Errors
        ///
        /// As [`exists`](Self::exists) is refused, and
        /// [`FilesErrorKind::Unsupported`] where the platform tells no
        /// time.
        ///
        /// [`FilesErrorKind::Unsupported`]: crate::FilesErrorKind::Unsupported
        fn modified(
            &self,
            path: &Below,
        ) -> impl Future<Output = Result<Option<SystemTime>, FilesError>> + Send => modified_boxed;
    }
    /// [`Files`] as a trait object: every `Files` is one.
    pub trait DynFiles;
}
