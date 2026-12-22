//! What an archive holds: an entry, and what kind of thing it is.

use std::fmt;

use crate::{Kind, Limits};

/// The bits of a mode an entry keeps: its permissions, and the set-user,
/// set-group and sticky bits.
pub(crate) const MODE: u32 = 0o7777;

/// What an entry of an archive is.
///
/// A link, a device and a pipe are told as what they are and nothing more:
/// this crate makes none of them and follows none, and what to do with one
/// is the caller's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum EntryKind {
    /// A plain file, with what it holds.
    File,
    /// A directory.
    Directory,
    /// Another name for a file the archive holds elsewhere.
    HardLink,
    /// A symbolic link.
    SymbolicLink,
    /// A character device.
    CharacterDevice,
    /// A block device.
    BlockDevice,
    /// A named pipe.
    Fifo,
}

impl EntryKind {
    /// Every kind, in the order they are declared.
    pub const ALL: [Self; 7] = [
        Self::File,
        Self::Directory,
        Self::HardLink,
        Self::SymbolicLink,
        Self::CharacterDevice,
        Self::BlockDevice,
        Self::Fifo,
    ];

    /// The kind's name, in `snake_case`: the one it has in every language,
    /// and what a vector expects.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::File => "file",
            Self::Directory => "directory",
            Self::HardLink => "hard_link",
            Self::SymbolicLink => "symbolic_link",
            Self::CharacterDevice => "character_device",
            Self::BlockDevice => "block_device",
            Self::Fifo => "fifo",
        }
    }
}

impl fmt::Display for EntryKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// One entry of an archive: its path, what it is, its mode, and what it
/// holds where it is a file.
///
/// The path is relative, its segments joined by `/`, none of them empty,
/// `.` or `..`, with no `\` and no NUL: it stays below whatever directory
/// it is joined to.
///
/// Its `Debug` shows neither its path nor what it holds: an archive is a
/// stranger's, or holds a credential, and an entry is the thing most often
/// printed.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Entry<'a> {
    pub(crate) path: String,
    pub(crate) kind: EntryKind,
    pub(crate) mode: u32,
    pub(crate) bytes: &'a [u8],
    pub(crate) size: u64,
}

impl<'a> Entry<'a> {
    /// A file at `path` that holds `bytes`, for an archive that is
    /// written. Of `mode` its lowest twelve bits are kept.
    ///
    /// # Errors
    ///
    /// Where `path` is not one an entry has, by the [`Kind`] an archive
    /// that names it is refused by.
    pub fn file(path: &str, mode: u32, bytes: &'a [u8]) -> Result<Self, Kind> {
        Ok(Self {
            bytes,
            // A slice holds no more bytes than a `u64` counts.
            size: u64::try_from(bytes.len()).unwrap_or(u64::MAX),
            ..Entry::of(path, EntryKind::File, mode)?
        })
    }

    /// Its path, below the directory the archive is unpacked into.
    #[must_use]
    pub fn path(&self) -> &str {
        &self.path
    }

    /// What it is.
    #[must_use]
    pub const fn kind(&self) -> EntryKind {
        self.kind
    }

    /// Its permission bits as the archive gives them, the set-user,
    /// set-group and sticky bits among them: the lowest twelve bits of its
    /// mode. What a file made from it is given is the caller's to say.
    #[must_use]
    pub const fn mode(&self) -> u32 {
        self.mode
    }

    /// How many bytes it holds: those of [`bytes`](Self::bytes), which is
    /// none for anything but a file.
    #[must_use]
    pub const fn size(&self) -> u64 {
        self.size
    }

    /// What it holds, borrowed from the archive: nothing for anything but
    /// a file.
    #[must_use]
    pub const fn bytes(&self) -> &'a [u8] {
        self.bytes
    }
}

impl Entry<'static> {
    /// An entry of `kind` at `path` that holds nothing, for an archive
    /// that is written: a directory, a link, a device, a pipe or an empty
    /// file. Of `mode` its lowest twelve bits are kept.
    ///
    /// A link is written with no target, as none is read: this crate
    /// tells a link and never where it points.
    ///
    /// # Errors
    ///
    /// Where `path` is not one an entry has, by the [`Kind`] an archive
    /// that names it is refused by.
    pub fn of(path: &str, kind: EntryKind, mode: u32) -> Result<Self, Kind> {
        // A path that is written is as long and as deep as it is: the
        // limits are a reader's.
        let any = Limits::new().path_bytes(usize::MAX).depth(usize::MAX);
        let path = crate::path::read(path.as_bytes(), any)?.ok_or(Kind::EmptyPath)?;
        Ok(Self {
            path,
            kind,
            mode: mode & MODE,
            bytes: &[],
            size: 0,
        })
    }
}

impl fmt::Debug for Entry<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Entry")
            .field("kind", &self.kind)
            .field("mode", &format_args!("{:o}", self.mode))
            .field("size", &self.size)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_kind_has_one_name_and_is_shown_as_it() {
        let names: Vec<&str> = EntryKind::ALL.iter().map(|kind| kind.name()).collect();
        assert_eq!(
            names,
            [
                "file",
                "directory",
                "hard_link",
                "symbolic_link",
                "character_device",
                "block_device",
                "fifo"
            ]
        );
        for kind in EntryKind::ALL {
            assert_eq!(kind.to_string(), kind.name());
        }
    }

    #[test]
    fn an_entry_answers_what_it_was_read_as_and_shows_neither_path_nor_bytes() {
        let entry = Entry {
            path: "keys/token-4f9a".to_owned(),
            kind: EntryKind::File,
            mode: 0o4755,
            bytes: b"hunter2",
            size: 7,
        };
        assert_eq!(entry.path(), "keys/token-4f9a");
        assert_eq!(entry.kind(), EntryKind::File);
        assert_eq!(entry.mode(), 0o4755);
        assert_eq!(entry.size(), 7);
        assert_eq!(entry.bytes(), b"hunter2");
        assert_eq!(
            format!("{entry:?}"),
            "Entry { kind: File, mode: 4755, size: 7, .. }"
        );
    }
}
