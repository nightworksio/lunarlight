//! A file written a piece at a time, which is at its place whole or not at
//! all.

mod objects;

use std::time::SystemTime;

use crate::{Below, FilesError, Kept};

lunarlight_port::port! {
    /// [`Files`](crate::Files) that take a file a piece at a time, so that
    /// none is held whole.
    ///
    /// A path is walked as [`Files::write`](crate::Files::write) walks one,
    /// and what lands lands as one: a reader sees the old file or the new one,
    /// never part of either.
    pub trait StagedFiles: Sync {
        /// A file for `path`, made as `kept` says, that nobody sees until it
        /// lands: beside its place, under a name of its own.
        ///
        /// # Errors
        ///
        /// As [`Files::write`](crate::Files::write) is refused on the way to
        /// the file.
        fn stage(
            &self,
            path: &Below,
            kept: Kept,
        ) -> impl Future<Output = Result<Box<dyn DynStaged>, FilesError>> + Send => stage_boxed;

        /// Takes away what staged files left behind, as those of a process
        /// that died did, where nothing was added to it since `before`: `most`
        /// of them at most, and answers how many. A caller answered `most`
        /// asks again.
        ///
        /// A file still being staged is told from one left behind by its age
        /// alone, so `before` lies further back than the longest a file takes
        /// to come. And it is told from another program's by what the
        /// implementation was told is this program's own.
        ///
        /// # Errors
        ///
        /// [`FilesErrorKind::Unsupported`](crate::FilesErrorKind::Unsupported)
        /// where the platform does not name what was left, or the
        /// implementation was not told which of it is this program's, and the
        /// platform's refusal otherwise.
        fn sweep(
            &self,
            before: SystemTime,
            most: usize,
        ) -> impl Future<Output = Result<usize, FilesError>> + Send => sweep_boxed;
    }
    /// [`StagedFiles`] as a trait object: every `StagedFiles` is one.
    pub trait DynStagedFiles;
}

lunarlight_port::port! {
    /// A file being written, which [`StagedFiles::stage`] made.
    ///
    /// Once it landed, was abandoned or refused a piece, it is spent: every
    /// call after is refused. So is one a call of which was let go of before
    /// it answered, as nobody knows how much of it was done. One let go of before is given up on, and what it
    /// wrote is taken away at once where the platform can, and by
    /// [`StagedFiles::sweep`] where it cannot.
    pub trait Staged: Send {
        /// Writes `piece` after what was written.
        ///
        /// # Errors
        ///
        /// The platform's refusal, as of a full disk, after which what was
        /// written is given up on.
        fn add(&mut self, piece: Vec<u8>) -> impl Future<Output = Result<(), FilesError>> + Send => add_boxed;

        /// Makes what was written durable and moves it to its place, whole, in
        /// place of whatever file was there.
        ///
        /// # Errors
        ///
        /// As [`Files::write`](crate::Files::write) says. What is at its place
        /// is whole: the new file where the refusal is
        /// [`FilesErrorKind::Unflushed`](crate::FilesErrorKind::Unflushed),
        /// either where it is
        /// [`FilesErrorKind::Unavailable`](crate::FilesErrorKind::Unavailable),
        /// and the file that was there otherwise.
        fn land(&mut self) -> impl Future<Output = Result<(), FilesError>> + Send => land_boxed;

        /// Takes away what was written, and leaves the file at its place as it
        /// is.
        ///
        /// # Errors
        ///
        /// The platform's refusal, after which what was written is left for
        /// [`StagedFiles::sweep`].
        fn abandon(&mut self) -> impl Future<Output = Result<(), FilesError>> + Send => abandon_boxed;
    }
    /// [`Staged`] as a trait object: every `Staged` is one.
    pub trait DynStaged;
}
