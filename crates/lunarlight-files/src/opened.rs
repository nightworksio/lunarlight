//! A file read a piece at a time, every piece of one version of it.

mod objects;

use std::time::SystemTime;

use crate::{Below, FilesError};

lunarlight_port::port! {
    /// [`Files`](crate::Files) that are read a piece at a time, so that none is
    /// held whole.
    ///
    /// A path is walked as [`Files::read`](crate::Files::read) walks one, and
    /// what that refuses is refused here.
    pub trait OpenedFiles: Sync {
        /// The file at `path`, to be read a piece at a time; nothing where it,
        /// or a directory on the way, is not there.
        ///
        /// # Errors
        ///
        /// As [`Files::read`](crate::Files::read) is refused, but for a bound:
        /// how long the file is is said by its [`Version`], and nothing of it
        /// is read yet.
        fn open(
            &self,
            path: &Below,
        ) -> impl Future<Output = Result<Option<Box<dyn DynOpened>>, FilesError>> + Send => open_boxed;
    }
    /// [`OpenedFiles`] as a trait object: every `OpenedFiles` is one.
    pub trait DynOpenedFiles;
}

lunarlight_port::port! {
    /// A file being read, which [`OpenedFiles::open`] opened: one version of
    /// it, whatever becomes of the file at its path.
    pub trait Opened: Send {
        /// Which version it is, as it was when it was opened.
        fn version(&self) -> Version => version_erased;

        /// The bytes from the byte `first`, the file's first being 0: `most` at
        /// most, and as many of them as the implementation reads at once, at
        /// least one where the file has any there. None at its end or past it.
        ///
        /// Asked on after the bytes it answered, it reads the file whole in
        /// turn. It may be asked for any others.
        ///
        /// # Errors
        ///
        /// [`FilesErrorKind::Changed`](crate::FilesErrorKind::Changed) where
        /// the file is no longer the version it was opened as and that version
        /// cannot be read any more: no byte of another is answered. The
        /// platform's refusal otherwise.
        fn read(
            &mut self,
            first: u64,
            most: u64,
        ) -> impl Future<Output = Result<Vec<u8>, FilesError>> + Send => read_boxed;
    }
    /// [`Opened`] as a trait object: every `Opened` is one.
    pub trait DynOpened;
}

/// Which version of a file one is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    /// How many bytes it is.
    pub length: u64,
    /// Its entity tag, written as an `ETag` writes a strong one, in quotes: a
    /// file written in its place has another. It says nothing of what the file
    /// holds or of where it is kept.
    pub tag: String,
    /// When it was last changed, where the implementation tells.
    pub modified: Option<SystemTime>,
}

impl Version {
    /// How many of the `most` bytes from the byte `first` it has: what an
    /// implementation holds a read to.
    #[must_use]
    pub fn holds(&self, first: u64, most: u64) -> u64 {
        self.length.saturating_sub(first).min(most)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_version_holds_the_bytes_before_its_end() {
        let version = Version {
            length: 9,
            tag: String::new(),
            modified: None,
        };
        for (first, most, held) in [(0, 9, 9), (0, 4, 4), (7, 4, 2), (9, 4, 0), (12, 4, 0)] {
            assert_eq!(version.holds(first, most), held, "{first} {most}");
        }
    }
}
