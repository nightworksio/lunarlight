//! Files on the disks of `.github/scripts/disks.sh`: images of the formats an
//! external drive has. An empty file has another number there after each move
//! on a Mac, and exFAT names a file or a directory in no single step.

#[cfg(test)]
#[cfg(unix)]
mod disks {
    use std::path::PathBuf;

    use lunarlight_files::{Below, FilesErrorKind, Kept, Place};
    use lunarlight_files_std::{Directory, Unpack, UnpackError};
    use lunarlight_tar::{Entry, write};

    const DISKS: [&str; 2] = ["LUNARLIGHT_TEST_EXFAT", "LUNARLIGHT_TEST_FAT32"];

    /// A directory of this test's own on the disk `variable` names.
    fn disk(variable: &str, test: &str) -> (Directory, PathBuf) {
        let disk = std::env::var_os(variable).expect("disks.sh mounts the disks");
        let root = PathBuf::from(disk).join(test);
        std::fs::create_dir(&root).unwrap();
        (Directory::new(&root), root)
    }

    fn below(path: &str) -> Below {
        Below::new(path).unwrap()
    }

    #[test]
    #[ignore = "it needs a disk of its own: .github/scripts/disks.sh runs it"]
    fn a_file_is_made_new_and_moved_and_never_over_anything() {
        for variable in DISKS {
            let (files, root) = disk(variable, "moved");
            for (name, holds) in [("full", &b"state"[..]), ("empty", b"")] {
                let (old, new) = (below(name), below(&format!("moved/{name}")));
                assert_eq!(files.create_blocking(&old, holds, Kept::PRIVATE), Ok(true));
                assert_eq!(files.create_blocking(&old, b"x", Kept::PRIVATE), Ok(false));
                assert_eq!(files.rename_blocking(&old, &new, Kept::PRIVATE), Ok(true));
                assert_eq!(files.create_blocking(&old, b"x", Kept::PRIVATE), Ok(true));
                assert_eq!(files.rename_blocking(&old, &new, Kept::PRIVATE), Ok(false));
                assert_eq!(std::fs::read(root.join("moved").join(name)).unwrap(), holds);
            }
            let (from, to) = (below("moved"), below("whole"));
            assert_eq!(files.rename_blocking(&from, &to, Kept::PRIVATE), Ok(true));
            assert_eq!(std::fs::read_dir(root.join("whole")).unwrap().count(), 2);
            files
                .write_blocking(&below("whole/full"), b"over", Kept::PRIVATE)
                .unwrap();
            assert_eq!(std::fs::read(root.join("whole/full")).unwrap(), b"over");
        }
        let (files, _) = disk(DISKS[0], "whole");
        let whole = Kept::PRIVATE.named_whole(true);
        let refused = files.create_blocking(&below("a"), b"a", whole).unwrap_err();
        assert_eq!(refused.reason(), FilesErrorKind::Unsupported, "{refused}");
    }

    #[test]
    #[ignore = "it needs a disk of its own: .github/scripts/disks.sh runs it"]
    fn an_archive_is_unpacked_whole_or_not_at_all() {
        let file = |path: &str, holds: &'static [u8]| Entry::file(path, 0o644, holds).unwrap();
        let packed = write(&[file("d/a", b"a"), file("d/empty", b""), file("z", b"z")]);
        for variable in DISKS {
            let (files, root) = disk(variable, "unpacked");
            std::fs::create_dir(root.join("d")).unwrap();
            files.unpack(&packed, Place::Root, Unpack::new()).unwrap();
            assert_eq!(std::fs::read(root.join("d/a")).unwrap(), b"a");
            std::fs::remove_dir_all(root.join("d")).unwrap();
            let refused = files.unpack(&packed, Place::Root, Unpack::new());
            assert_eq!(refused, Err(UnpackError::Taken(below("z"))));
            assert!(!root.join("d").exists());
        }
    }
}
