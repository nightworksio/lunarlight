//! What an archive holds: an entry, and what kind of thing it is.

use std::fmt;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::{Kind, Limits, Names};

/// The bits of a mode an entry keeps: its permissions, and the set-user,
/// set-group and sticky bits.
pub(crate) const MODE: u32 = 0o7777;

/// What an entry of an archive is.
///
/// A link, a device and a pipe are told as what they are and nothing more:
/// this crate makes none of them and follows none, and what to do with one
/// is the caller's. An archive that holds one is refused unless the caller
/// asks for them, by [`Limits::others`].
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
    /// Anything else, which this crate cannot give what it holds: a sparse
    /// file, a label, a part of a file another archive goes on with, or a
    /// type of the writer's own. It is read past, and none is written.
    Other,
}

impl EntryKind {
    /// Every kind, in the order they are declared.
    pub const ALL: [Self; 8] = [
        Self::File,
        Self::Directory,
        Self::HardLink,
        Self::SymbolicLink,
        Self::CharacterDevice,
        Self::BlockDevice,
        Self::Fifo,
        Self::Other,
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
            Self::Other => "other",
        }
    }
}

impl fmt::Display for EntryKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// Whose an entry is, by the numbers a Unix system has for a person and a
/// group. The names beside them are not read: what a name stands for is the
/// machine's the archive was made on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Owner {
    /// The person's.
    pub user: u64,
    /// The group's.
    pub group: u64,
}

/// A time, as an archive holds one: `nanos` after the second `seconds` after
/// 1970 began, which is below zero for one before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Time {
    pub(crate) seconds: i64,
    pub(crate) nanos: u32,
}

impl Time {
    /// The time `nanos` after the second `seconds`; nothing where that is a
    /// second or more.
    #[must_use]
    pub const fn new(seconds: i64, nanos: u32) -> Option<Self> {
        if nanos < 1_000_000_000 {
            Some(Self { seconds, nanos })
        } else {
            None
        }
    }

    /// The whole seconds after 1970, rounded down.
    #[must_use]
    pub const fn seconds(self) -> i64 {
        self.seconds
    }

    /// The billionths of a second after those.
    #[must_use]
    pub const fn nanos(self) -> u32 {
        self.nanos
    }
}

/// The time as the standard library holds one, where the platform's reaches
/// that far.
impl TryFrom<Time> for SystemTime {
    type Error = Time;

    fn try_from(time: Time) -> Result<Self, Time> {
        let second = match u64::try_from(time.seconds) {
            Ok(after) => UNIX_EPOCH.checked_add(Duration::from_secs(after)),
            Err(_) => UNIX_EPOCH.checked_sub(Duration::from_secs(time.seconds.unsigned_abs())),
        };
        second
            .and_then(|second| second.checked_add(Duration::new(0, time.nanos)))
            .ok_or(time)
    }
}

/// The time `at` is; nothing for one further from 1970 than an archive holds.
impl TryFrom<SystemTime> for Time {
    type Error = SystemTime;

    fn try_from(at: SystemTime) -> Result<Self, SystemTime> {
        let time = match at.duration_since(UNIX_EPOCH) {
            Ok(after) => i64::try_from(after.as_secs())
                .ok()
                .and_then(|seconds| Self::new(seconds, after.subsec_nanos())),
            Err(before) => {
                let before = before.duration();
                Self::before(before.as_secs(), before.subsec_nanos())
            }
        };
        time.ok_or(at)
    }
}

impl Time {
    /// The time `whole` seconds and `nanos` before 1970.
    pub(crate) fn before(whole: u64, nanos: u32) -> Option<Self> {
        let seconds = 0_i64.checked_sub_unsigned(whole)?;
        if nanos == 0 {
            return Self::new(seconds, 0);
        }
        // Counted up from the second below it.
        Self::new(
            seconds.checked_sub(1)?,
            1_000_000_000_u32.checked_sub(nanos)?,
        )
    }
}

/// What an archive says of an entry before what it holds: its path, what it
/// is, its mode, whose it is, when it was last changed and how many bytes
/// follow.
///
/// The path is relative, its segments joined by `/`, none of them empty,
/// `.` or `..`, with no `\` and no NUL: it stays below whatever directory
/// it is joined to.
///
/// Its `Debug` does not show its path, which may name whose it is.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Head {
    pub(crate) path: Vec<u8>,
    pub(crate) kind: EntryKind,
    pub(crate) mode: u32,
    pub(crate) owner: Option<Owner>,
    pub(crate) modified: Option<Time>,
    pub(crate) size: u64,
}

impl Head {
    /// An entry of `kind` at `path` that holds nothing, for an archive that
    /// is written: a directory, a link, a device, a pipe or an empty file.
    /// Of `mode` its lowest twelve bits are kept. It is root's, and was
    /// changed as 1970 began, unless it is said.
    ///
    /// A path may be no text, as a name on a Unix disk may be. A link is
    /// written with no target, as none is read: this crate tells a link and
    /// never where it points.
    ///
    /// # Errors
    ///
    /// Where `path` is not one an entry has, by the [`Kind`] an archive
    /// that names it is refused by, and [`Kind::Unsupported`] for
    /// [`EntryKind::Other`], which is not written.
    pub fn of(path: impl AsRef<[u8]>, kind: EntryKind, mode: u32) -> Result<Self, Kind> {
        if kind == EntryKind::Other {
            return Err(Kind::Unsupported);
        }
        // A path that is written is as long and as deep as it is, and any
        // name a disk holds: the limits are a reader's.
        let any = Limits::new()
            .path_bytes(usize::MAX)
            .depth(usize::MAX)
            .names(Names::Bytes);
        let path = crate::path::read(path.as_ref(), any)?.ok_or(Kind::EmptyPath)?;
        Ok(Self {
            path,
            kind,
            mode: mode & MODE,
            owner: Some(Owner::default()),
            modified: Some(Time::default()),
            size: 0,
        })
    }

    /// A file at `path` of `size` bytes, which are written after it, as
    /// [`of`](Self::of) makes an entry.
    ///
    /// # Errors
    ///
    /// As [`of`](Self::of).
    pub fn file(path: impl AsRef<[u8]>, mode: u32, size: u64) -> Result<Self, Kind> {
        Ok(Self {
            size,
            ..Self::of(path, EntryKind::File, mode)?
        })
    }

    /// The same, `owner`'s.
    #[must_use]
    pub fn owned_by(self, owner: Owner) -> Self {
        Self {
            owner: Some(owner),
            ..self
        }
    }

    /// The same, last changed at `time`.
    #[must_use]
    pub fn modified_at(self, time: Time) -> Self {
        Self {
            modified: Some(time),
            ..self
        }
    }

    /// Its path, below the directory the archive is unpacked into; nothing
    /// where it is no text, which only a reader that was told to read
    /// [any bytes](Names::Bytes) as a name answers.
    #[must_use]
    pub fn path(&self) -> Option<&str> {
        str::from_utf8(&self.path).ok()
    }

    /// The bytes of its path, as a Unix file system holds them.
    #[must_use]
    pub fn path_bytes(&self) -> &[u8] {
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

    /// Whose it is, as the archive says; nothing where what it says is no
    /// number. An archive says what its writer liked, and root among them:
    /// whether a file is given away by it is the caller's to say.
    #[must_use]
    pub const fn owner(&self) -> Option<Owner> {
        self.owner
    }

    /// When it was last changed, as the archive says; nothing where what it
    /// says is no time.
    #[must_use]
    pub const fn modified(&self) -> Option<Time> {
        self.modified
    }

    /// How many bytes of it are answered: none for anything but a file. An
    /// entry of [`EntryKind::Other`] may hold some, which are read past.
    #[must_use]
    pub const fn size(&self) -> u64 {
        self.size
    }
}

impl fmt::Debug for Head {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Head")
            .field("kind", &self.kind)
            .field("mode", &format_args!("{:o}", self.mode))
            .field("size", &self.size)
            .finish_non_exhaustive()
    }
}

/// One entry of an archive that is held whole: its [`Head`], and what it
/// holds where it is a file.
///
/// Its `Debug` shows neither its path nor what it holds: an archive is a
/// stranger's, or holds a credential, and an entry is the thing most often
/// printed.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Entry<'a> {
    pub(crate) head: Head,
    pub(crate) bytes: &'a [u8],
}

impl<'a> Entry<'a> {
    /// A file at `path` that holds `bytes`, for an archive that is
    /// written, as [`Head::of`] makes an entry.
    ///
    /// # Errors
    ///
    /// Where `path` is not one an entry has, by the [`Kind`] an archive
    /// that names it is refused by.
    pub fn file(path: impl AsRef<[u8]>, mode: u32, bytes: &'a [u8]) -> Result<Self, Kind> {
        // A slice holds no more bytes than a `u64` counts.
        let size = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
        Ok(Self {
            head: Head::file(path, mode, size)?,
            bytes,
        })
    }

    /// The same, `owner`'s.
    #[must_use]
    pub fn owned_by(self, owner: Owner) -> Self {
        Self {
            head: self.head.owned_by(owner),
            ..self
        }
    }

    /// The same, last changed at `time`.
    #[must_use]
    pub fn modified_at(self, time: Time) -> Self {
        Self {
            head: self.head.modified_at(time),
            ..self
        }
    }

    /// What the archive says of it: whose it is and when it was changed
    /// among the rest.
    #[must_use]
    pub const fn head(&self) -> &Head {
        &self.head
    }

    /// Its path, as [`Head::path`] answers it.
    #[must_use]
    pub fn path(&self) -> Option<&str> {
        self.head.path()
    }

    /// What it is.
    #[must_use]
    pub const fn kind(&self) -> EntryKind {
        self.head.kind
    }

    /// Its permission bits, as [`Head::mode`] answers them.
    #[must_use]
    pub const fn mode(&self) -> u32 {
        self.head.mode
    }

    /// How many bytes it holds: those of [`bytes`](Self::bytes), which is
    /// none for anything but a file.
    #[must_use]
    pub const fn size(&self) -> u64 {
        self.head.size
    }

    /// What it holds, borrowed from the archive: nothing for anything but
    /// a file.
    #[must_use]
    pub const fn bytes(&self) -> &'a [u8] {
        self.bytes
    }
}

impl Entry<'static> {
    /// An entry of `kind` at `path` that holds nothing, as [`Head::of`]
    /// makes one.
    ///
    /// # Errors
    ///
    /// Where `path` is not one an entry has, by the [`Kind`] an archive
    /// that names it is refused by.
    pub fn of(path: impl AsRef<[u8]>, kind: EntryKind, mode: u32) -> Result<Self, Kind> {
        Ok(Self {
            head: Head::of(path, kind, mode)?,
            bytes: &[],
        })
    }
}

impl fmt::Debug for Entry<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Entry")
            .field("kind", &self.head.kind)
            .field("mode", &format_args!("{:o}", self.head.mode))
            .field("size", &self.head.size)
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
                "fifo",
                "other"
            ]
        );
        for kind in EntryKind::ALL {
            assert_eq!(kind.to_string(), kind.name());
        }
    }

    #[test]
    fn an_entry_answers_what_it_was_read_as_and_shows_neither_path_nor_bytes() {
        let owner = Owner {
            user: 1000,
            group: 100,
        };
        let time = Time::new(1_700_000_000, 5).unwrap();
        let entry = Entry::file("keys/token-4f9a", 0o4755, b"hunter2")
            .unwrap()
            .owned_by(owner)
            .modified_at(time);
        assert_eq!(entry.path(), Some("keys/token-4f9a"));
        assert_eq!(entry.kind(), EntryKind::File);
        assert_eq!(entry.mode(), 0o4755);
        assert_eq!(entry.size(), 7);
        assert_eq!(entry.bytes(), b"hunter2");
        let head = entry.head();
        assert_eq!(head.path(), entry.path());
        assert_eq!(head.path_bytes(), b"keys/token-4f9a");
        let of = (head.kind(), head.mode(), head.size());
        assert_eq!(of, (entry.kind(), entry.mode(), entry.size()));
        assert_eq!((head.owner(), head.modified()), (Some(owner), Some(time)));
        assert_eq!(
            format!("{entry:?} {head:?}"),
            "Entry { kind: File, mode: 4755, size: 7, .. } Head { kind: File, mode: 4755, size: 7, .. }"
        );
        let untold = Head::of(b"caf\xe9", EntryKind::Fifo, 0).unwrap();
        assert_eq!(
            (untold.path(), untold.path_bytes()),
            (None, &b"caf\xe9"[..])
        );
    }

    #[test]
    fn a_time_is_whole_seconds_and_what_is_past_them_on_both_sides_of_1970() {
        assert_eq!(Time::new(1, 1_000_000_000), None);
        let half = Duration::from_millis(1_500);
        let (after, before) = (UNIX_EPOCH + half, UNIX_EPOCH - half);
        for (at, seconds, nanos) in [
            (UNIX_EPOCH, 0, 0),
            (after, 1, 500_000_000),
            (before, -2, 500_000_000),
            (UNIX_EPOCH - Duration::from_secs(2), -2, 0),
        ] {
            let time = Time::try_from(at).unwrap();
            assert_eq!((time.seconds(), time.nanos()), (seconds, nanos));
            assert_eq!(SystemTime::try_from(time), Ok(at));
        }
        assert!(Time::new(-2, 999_999_999) < Time::new(-1, 0));
        let most = i64::MAX.unsigned_abs();
        assert_eq!(Time::before(most, 1), Time::new(i64::MIN, 999_999_999));
        assert_eq!(Time::before(most + 1, 0), Time::new(i64::MIN, 0));
        assert_eq!(Time::before(most + 1, 1), None);
        assert_eq!(Time::before(most + 2, 0), None);
        // The last second a clock counts is past what a platform's holds.
        let last = Time::new(i64::MAX, 999_999_999).unwrap();
        let back = SystemTime::try_from(last).ok().map(Time::try_from);
        assert!(back.is_none_or(|back| back == Ok(last)));
    }
}
