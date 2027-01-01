//! What a write makes, and whose the way to it must be.

/// The permission bits a mode may hold: read, write and run for the owner,
/// the group and everyone else. A set-id bit or the sticky bit is never made
/// by a write.
const PERMISSION_BITS: u32 = 0o777;

/// What a write makes: the mode of the file, the mode of each directory it
/// makes on the way, whether it makes those at all, whether every
/// directory below the root on the way must be the writer's own, whose what
/// it makes is, and whether a file made new may take its name empty first.
///
/// A mode is the Unix permission bits, and holds none beyond `0o777`. The
/// file is given its mode exactly, whatever the process's umask, so a file
/// another program reads has the mode that program needs, and an owner-only
/// file is never wider. A caller that leaves that to whoever started the
/// program asks for [`narrowed_by_umask`](Self::narrowed_by_umask). A
/// platform with no modes leaves them out, as its implementation says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Kept {
    file: u32,
    directory: u32,
    makes: bool,
    owned: bool,
    modes: Modes,
    owner: Owner,
    naming: Naming,
}

/// What a mode is given as.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Modes {
    /// Exactly, whatever the umask.
    Exact,
    /// As the system makes a file: without the bits of the umask.
    Narrowed,
}

/// How a file made only where none is may take its name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Naming {
    /// In as few steps as the file system has, of which the first may leave
    /// an empty file at the name.
    AnyWay,
    /// In one step alone, with all it holds.
    Whole,
}

/// Whose what a write makes is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Owner {
    /// The writer's.
    Writer,
    /// That of the owner of the directory it is made in, where the writer
    /// may give a file away.
    Inherited,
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
        modes: Modes::Exact,
        owner: Owner::Writer,
        naming: Naming::AnyWay,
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
        owned: false,
        ..Self::OWNER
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

    /// The same, its modes narrowed by the process's umask where `narrowed`
    /// says so, as the system makes a file whose maker says nothing more.
    /// For a program whose person sets the umask to say who reads what it
    /// makes; a file another program must read asks for its mode exactly.
    #[must_use]
    pub const fn narrowed_by_umask(self, narrowed: bool) -> Self {
        let modes = if narrowed {
            Modes::Narrowed
        } else {
            Modes::Exact
        };
        Self { modes, ..self }
    }

    /// The same, what root makes given to the owner and the group of the
    /// directory it is made in where `inherited` says so. For a program a
    /// person runs with `sudo` once, over files that are theirs: what it
    /// left as root's they could not write again.
    ///
    /// It is given away by its own handle, before it has its name, so
    /// nothing else is given in its place. A writer that is not root gives
    /// nothing away, and what it makes is its own.
    ///
    /// Asked for with [`owning`](Self::owning), the directories on the way
    /// may be root's or those of the owner of the implementation's own
    /// root, which is who the caller trusts by naming it, and nobody
    /// else's.
    #[must_use]
    pub const fn inheriting_owner(self, inherited: bool) -> Self {
        let owner = if inherited {
            Owner::Inherited
        } else {
            Owner::Writer
        };
        Self { owner, ..self }
    }

    /// The same, a file that [`Files::create`](crate::Files::create) makes
    /// taking its name with all it holds, in one step, where `whole` says so.
    /// An implementation that has no such step on the file system it is over
    /// refuses the file as
    /// [`FilesErrorKind::Unsupported`](crate::FilesErrorKind::Unsupported),
    /// with nothing made. Unless it is asked, the name may be taken by an
    /// empty file first, which a crash in that moment leaves.
    ///
    /// It is for a file whose standing there means something before it is
    /// read, as a lock's does.
    #[must_use]
    pub const fn named_whole(self, whole: bool) -> Self {
        let naming = if whole { Naming::Whole } else { Naming::AnyWay };
        Self { naming, ..self }
    }

    /// Whether a file made new takes its name in one step or not at all.
    #[must_use]
    pub const fn is_named_whole(self) -> bool {
        matches!(self.naming, Naming::Whole)
    }

    /// Whether the umask narrows the modes.
    #[must_use]
    pub const fn is_narrowed_by_umask(self) -> bool {
        matches!(self.modes, Modes::Narrowed)
    }

    /// Whether what root makes goes to the owner of its directory.
    #[must_use]
    pub const fn inherits_owner(self) -> bool {
        matches!(self.owner, Owner::Inherited)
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

    #[test]
    fn a_mode_is_exact_and_a_file_its_writer_s_unless_it_is_said() {
        for kept in [Kept::OWNER, Kept::PRIVATE, Kept::SHARED] {
            assert!(!kept.is_narrowed_by_umask() && !kept.inherits_owner());
            let narrowed = kept.narrowed_by_umask(true);
            assert!(narrowed.is_narrowed_by_umask() && !narrowed.inherits_owner());
            assert_eq!(narrowed.narrowed_by_umask(false), kept);
            let inherited = kept.inheriting_owner(true);
            assert!(inherited.inherits_owner() && !inherited.is_narrowed_by_umask());
            assert_eq!(inherited.file_mode(), kept.file_mode());
            assert_eq!(inherited.inheriting_owner(false), kept);
            assert!(!kept.is_named_whole());
            let whole = kept.named_whole(true);
            assert!(whole.is_named_whole() && !whole.inherits_owner());
            assert_eq!(whole.named_whole(false), kept);
        }
    }
}
