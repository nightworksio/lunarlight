//! The port a program reaches its files through.

use crate::{Below, FilesError, Kept};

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
    /// file as it was.
    ///
    /// A reference to an implementation, a `Box` of one and an `Arc` of one
    /// are each one, and so is a `dyn DynFiles`, so code generic over
    /// `Files` takes any of them with no wrapper type between.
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
        /// where the platform can, so the rename survives a crash. A link
        /// standing at its name is replaced and not followed.
        ///
        /// # Errors
        ///
        /// Where a step on the way is a link or not a directory, is
        /// somebody else's and `kept` asks for the writer's own, or is
        /// missing and `kept` makes none, or the platform refuses the write
        /// or the rename. A failure after the rename, in flushing the
        /// directory, is reported too: the new file is in place, and may not
        /// survive a crash.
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
        /// platform refuses the removal, as it does a directory's.
        fn remove(&self, path: &Below) -> impl Future<Output = Result<bool, FilesError>> + Send => remove_boxed;
    }
    /// [`Files`] as a trait object: every `Files` is one.
    pub trait DynFiles;
}

#[cfg(test)]
mod tests;
