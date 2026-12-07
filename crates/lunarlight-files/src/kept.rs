//! What a write makes, and whose the way to it must be.

/// The permission bits a mode may hold: read, write and run for the owner,
/// the group and everyone else. A set-id bit or the sticky bit is never made
/// by a write.
const PERMISSION_BITS: u32 = 0o777;

/// What a write makes: the mode of the file, the mode of each directory it
/// makes on the way, whether it makes those at all, and whether every
/// directory below the root on the way must be the writer's own.
///
/// A mode is the Unix permission bits, and holds none beyond `0o777`. The
/// file is given its mode exactly, whatever the process's umask, so a file
/// another program reads has the mode that program needs, and an owner-only
/// file is never wider. A platform with no modes leaves them out, as its
/// implementation says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Kept {
    file: u32,
    directory: u32,
    makes: bool,
    owned: bool,
}

impl Kept {
    /// Readable by its owner alone, in directories of the owner's own:
    /// files `0o600`, directories `0o700`, and every directory on the way
    /// the writer's. For state that may hold a credential.
    pub const OWNER: Self = Self {
        file: 0o600,
        directory: 0o700,
        makes: true,
        owned: true,
    };

    /// Readable by its owner alone, in directories that may be anybody's:
    /// for a directory shared with another user, such as a mounted volume,
    /// that the writer does not own.
    pub const PRIVATE: Self = Self {
        owned: false,
        ..Self::OWNER
    };

    /// Readable by anybody and written by its owner: files `0o644`,
    /// directories `0o755`.
    pub const SHARED: Self = Self {
        file: 0o644,
        directory: 0o755,
        makes: true,
        owned: false,
    };

    /// The same, with the file made as `mode`, its bits beyond `0o777` left
    /// out.
    #[must_use]
    pub const fn with_file_mode(self, mode: u32) -> Self {
        Self {
            file: mode & PERMISSION_BITS,
            ..self
        }
    }

    /// The same, with each directory made as `mode`, its bits beyond
    /// `0o777` left out.
    #[must_use]
    pub const fn with_directory_mode(self, mode: u32) -> Self {
        Self {
            directory: mode & PERMISSION_BITS,
            ..self
        }
    }

    /// The same, making the directories missing on the way where `makes`
    /// says so, and refusing the write where it does not and one is
    /// missing.
    #[must_use]
    pub const fn making(self, makes: bool) -> Self {
        Self { makes, ..self }
    }

    /// The same, holding every directory below the root on the way to be
    /// the writer's own where `owned` says so. One that is somebody else's
    /// is somewhere they can swap the file for their own after it is
    /// written.
    #[must_use]
    pub const fn owning(self, owned: bool) -> Self {
        Self { owned, ..self }
    }

    /// The mode the file is made with.
    #[must_use]
    pub const fn file_mode(self) -> u32 {
        self.file
    }

    /// The mode each directory the write makes is made with.
    #[must_use]
    pub const fn directory_mode(self) -> u32 {
        self.directory
    }

    /// Whether the write makes the directories missing on the way.
    #[must_use]
    pub const fn makes(self) -> bool {
        self.makes
    }

    /// Whether every directory below the root on the way must be the
    /// writer's own.
    #[must_use]
    pub const fn owned(self) -> bool {
        self.owned
    }
}

impl Default for Kept {
    /// [`Kept::OWNER`]: a file is readable by its owner alone unless the
    /// caller says otherwise.
    fn default() -> Self {
        Self::OWNER
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_kept_names_its_modes_and_whose_the_way_must_be() {
        let read = |kept: Kept| {
            (
                kept.file_mode(),
                kept.directory_mode(),
                kept.makes(),
                kept.owned(),
            )
        };
        assert_eq!(read(Kept::OWNER), (0o600, 0o700, true, true));
        assert_eq!(read(Kept::PRIVATE), (0o600, 0o700, true, false));
        assert_eq!(read(Kept::SHARED), (0o644, 0o755, true, false));
        assert_eq!(Kept::default(), Kept::OWNER);
    }

    #[test]
    fn each_part_is_changed_alone_and_a_mode_holds_permission_bits_only() {
        let kept = Kept::SHARED
            .with_file_mode(0o4640)
            .with_directory_mode(0o1750)
            .making(false)
            .owning(true);
        assert_eq!(kept.file_mode(), 0o640);
        assert_eq!(kept.directory_mode(), 0o750);
        assert!(!kept.makes());
        assert!(kept.owned());
        assert_eq!(Kept::OWNER.with_file_mode(0o640).directory_mode(), 0o700);
    }
}
