use std::cell::Cell;
use std::ffi::OsStr;
use std::os::unix::fs::{MetadataExt as _, symlink};
use std::path::Path;

use lunarlight_files::{FilesErrorKind, Kept};

use rustix::fd::OwnedFd;
use rustix::fs::{AtFlags, Mode, openat};
use rustix::io::Errno;

use super::{
    Calls, READING, SYSTEM, opened_where, read, remove, remove_directory, removed, write, written,
};
use crate::tests::{below, names, project, scratch, untouched};
use crate::{Directory, MOST_ATTEMPTS};

/// A pipe at `at`, which is neither a file nor a directory.
pub(crate) fn pipe(at: &Path) {
    let made = std::process::Command::new("mkfifo")
        .arg(at)
        .status()
        .unwrap();
    assert!(made.success());
}

pub(crate) fn mode(path: &Path) -> u32 {
    std::fs::symlink_metadata(path).unwrap().mode() & 0o777
}

#[test]
fn a_link_at_the_files_name_is_neither_read_nor_followed() {
    let (_dir, root, elsewhere) = project("link-at-name");
    std::fs::remove_file(root.join("config/kept.json")).unwrap();
    symlink(elsewhere.join("kept.json"), root.join("config/kept.json")).unwrap();
    let files = Directory::new(&root);

    let refused = files
        .read_blocking(&below("config/kept.json"), 64)
        .unwrap_err();

    assert_eq!(refused.reason(), FilesErrorKind::Escaped, "{refused}");
    assert!(untouched(&elsewhere));
}

#[test]
fn a_link_on_the_way_is_refused_for_every_call() {
    let (_dir, root, elsewhere) = project("link-on-the-way");
    symlink(&elsewhere, root.join("linked")).unwrap();
    let files = Directory::new(&root);
    let at = below("linked/kept.json");

    for refused in [
        files.read_blocking(&at, 64).unwrap_err(),
        files
            .write_blocking(&at, b"theirs", Kept::SHARED)
            .unwrap_err(),
        files.remove_blocking(&at).unwrap_err(),
    ] {
        assert_eq!(refused.reason(), FilesErrorKind::Escaped, "{refused}");
    }
    assert!(untouched(&elsewhere));
}

#[test]
fn a_write_replaces_a_link_at_its_name_rather_than_writing_through_it() {
    let (_dir, root, elsewhere) = project("replace-link");
    std::fs::remove_file(root.join("config/kept.json")).unwrap();
    symlink(elsewhere.join("kept.json"), root.join("config/kept.json")).unwrap();
    let files = Directory::new(&root);

    files
        .write_blocking(&below("config/kept.json"), b"ours", Kept::OWNER)
        .unwrap();

    let landed = std::fs::symlink_metadata(root.join("config/kept.json")).unwrap();
    assert!(landed.is_file());
    assert_eq!(
        std::fs::read(root.join("config/kept.json")).unwrap(),
        b"ours"
    );
    assert!(untouched(&elsewhere));
}

#[test]
fn a_link_taken_away_leaves_what_it_points_at() {
    let (_dir, root, elsewhere) = project("remove-link");
    symlink(elsewhere.join("kept.json"), root.join("pointer")).unwrap();
    let files = Directory::new(&root);

    assert_eq!(files.remove_blocking(&below("pointer")), Ok(true));

    assert!(std::fs::symlink_metadata(root.join("pointer")).is_err());
    assert!(untouched(&elsewhere));
}

#[test]
fn a_pipe_at_the_files_name_is_refused_without_waiting_on_it() {
    let (_dir, root, _elsewhere) = project("pipe");
    let pipe = root.join("config/pipe");
    let made = std::process::Command::new("mkfifo")
        .arg(&pipe)
        .status()
        .unwrap();
    assert!(made.success());
    let files = Directory::new(&root);

    let refused = files.read_blocking(&below("config/pipe"), 64).unwrap_err();

    assert_eq!(refused.reason(), FilesErrorKind::Escaped);
    assert_eq!(refused.detail(), "it is not a plain file");
}

#[test]
fn a_file_with_a_second_name_is_refused_unless_the_caller_lets_it_be_read() {
    let (_dir, root, elsewhere) = project("hard-link");
    std::fs::hard_link(elsewhere.join("kept.json"), root.join("linked.json")).unwrap();
    let at = below("linked.json");

    let refused = Directory::new(&root).read_blocking(&at, 64).unwrap_err();
    let read = Directory::new(&root)
        .refusing_hard_links(false)
        .read_blocking(&at, 64);

    assert_eq!(refused.reason(), FilesErrorKind::Escaped);
    assert_eq!(refused.detail(), "it has more than one name");
    assert_eq!(read, Ok(Some(b"SECRET=kept".to_vec())));
    assert_eq!(
        Directory::new(&root).read_blocking(&below("config/kept.json"), 64),
        Ok(Some(b"state".to_vec()))
    );
}

#[test]
fn a_file_and_the_directories_made_for_it_have_their_modes_exactly() {
    let dir = scratch("modes");
    let files = Directory::new(dir.path());

    files
        .write_blocking(&below("private/state/kept"), b"x", Kept::OWNER)
        .unwrap();
    files
        .write_blocking(
            &below("shared/kept"),
            b"x",
            Kept::SHARED
                .with_file_mode(0o664)
                .with_directory_mode(0o775),
        )
        .unwrap();

    assert_eq!(mode(&dir.path().join("private")), 0o700);
    assert_eq!(mode(&dir.path().join("private/state")), 0o700);
    assert_eq!(mode(&dir.path().join("private/state/kept")), 0o600);
    assert_eq!(
        mode(&dir.path().join("shared")),
        0o775,
        "wider than the umask"
    );
    assert_eq!(mode(&dir.path().join("shared/kept")), 0o664);
}

#[test]
fn a_file_written_again_takes_the_mode_of_the_write_and_a_directory_there_keeps_its_own() {
    let dir = scratch("modes-again");
    let files = Directory::new(dir.path());
    std::fs::create_dir(dir.path().join("there")).unwrap();
    std::fs::set_permissions(
        dir.path().join("there"),
        std::os::unix::fs::PermissionsExt::from_mode(0o751),
    )
    .unwrap();

    files
        .write_blocking(&below("there/kept"), b"x", Kept::SHARED)
        .unwrap();
    files
        .write_blocking(&below("there/kept"), b"y", Kept::OWNER)
        .unwrap();

    assert_eq!(mode(&dir.path().join("there")), 0o751);
    assert_eq!(mode(&dir.path().join("there/kept")), 0o600);
}

#[test]
fn a_write_asked_to_be_in_the_writers_own_refuses_somebody_elses_directory() {
    if rustix::process::geteuid().is_root() {
        return;
    }
    // `/usr` is the system's, below a root that is the system's too.
    let files = Directory::new("/");
    let refused = files
        .write_blocking(
            &below("usr/lunarlight-files-never-written"),
            b"x",
            Kept::OWNER.making(false),
        )
        .unwrap_err();
    assert_eq!(refused.reason(), FilesErrorKind::NotOwned, "{refused}");

    let dir = scratch("owned");
    Directory::new(dir.path())
        .write_blocking(&below("mine/kept"), b"x", Kept::OWNER)
        .unwrap();
}

#[test]
fn a_write_the_platform_refuses_says_so_in_its_words() {
    let dir = scratch("read-only");
    std::fs::create_dir(dir.path().join("closed")).unwrap();
    std::fs::set_permissions(
        dir.path().join("closed"),
        std::os::unix::fs::PermissionsExt::from_mode(0o500),
    )
    .unwrap();
    if rustix::process::geteuid().is_root() {
        return;
    }
    let files = Directory::new(dir.path());

    let refused = files
        .write_blocking(&below("closed/kept"), b"x", Kept::SHARED)
        .unwrap_err();
    let unmade = files
        .write_blocking(&below("closed/deeper/kept"), b"x", Kept::SHARED)
        .unwrap_err();

    assert_eq!(refused.reason(), FilesErrorKind::Refused);
    assert!(refused.detail().contains("denied"), "{refused}");
    assert_eq!(unmade.reason(), FilesErrorKind::Refused);
    std::fs::set_permissions(
        dir.path().join("closed"),
        std::os::unix::fs::PermissionsExt::from_mode(0o700),
    )
    .unwrap();
}

#[test]
fn a_root_that_is_a_file_is_refused() {
    let (_dir, root, _elsewhere) = project("root-file");
    let files = Directory::new(root.join("config/kept.json"));
    let refused = files.read_blocking(&below("x"), 8).unwrap_err();
    assert_eq!(refused.reason(), FilesErrorKind::Escaped);
}

#[test]
fn a_link_swapped_in_for_the_file_after_its_directory_was_reached_is_not_read() {
    let (dir, root, elsewhere) = project("race-read-name");
    let aside = dir.path().join("aside.json");
    let swap = || {
        std::fs::rename(root.join("config/kept.json"), &aside).unwrap();
        symlink(elsewhere.join("kept.json"), root.join("config/kept.json")).unwrap();
    };

    let refused = read(
        &Directory::new(&root),
        &below("config/kept.json"),
        64,
        &swap,
    )
    .unwrap_err();

    assert_eq!(refused.reason(), FilesErrorKind::Escaped);
    assert!(untouched(&elsewhere));
}

#[test]
fn a_link_swapped_in_above_the_file_after_it_was_reached_reaches_nothing_outside() {
    let (dir, root, elsewhere) = project("race-read-above");
    let aside = dir.path().join("aside");
    let swap = || {
        std::fs::rename(root.join("config"), &aside).unwrap();
        symlink(&elsewhere, root.join("config")).unwrap();
    };

    let read = read(
        &Directory::new(&root),
        &below("config/kept.json"),
        64,
        &swap,
    );

    assert_eq!(
        read,
        Ok(Some(b"state".to_vec())),
        "what was reached is what is read"
    );
}

#[test]
fn a_write_after_a_link_was_swapped_in_above_lands_where_the_walk_reached() {
    let (dir, root, elsewhere) = project("race-write-above");
    let aside = dir.path().join("aside");
    let swap = || {
        std::fs::rename(root.join("config"), &aside).unwrap();
        symlink(&elsewhere, root.join("config")).unwrap();
    };

    write(
        &Directory::new(&root),
        &below("config/kept.json"),
        b"ours",
        Kept::OWNER,
        &swap,
    )
    .unwrap();

    assert_eq!(std::fs::read(aside.join("kept.json")).unwrap(), b"ours");
    assert!(untouched(&elsewhere));
}

#[test]
fn a_link_planted_at_the_name_while_writing_is_replaced_and_not_followed() {
    let (_dir, root, elsewhere) = project("race-write-name");
    let plant = || {
        std::fs::remove_file(root.join("config/kept.json")).unwrap();
        symlink(elsewhere.join("kept.json"), root.join("config/kept.json")).unwrap();
    };

    write(
        &Directory::new(&root),
        &below("config/kept.json"),
        b"ours",
        Kept::OWNER,
        &plant,
    )
    .unwrap();

    assert!(
        std::fs::symlink_metadata(root.join("config/kept.json"))
            .unwrap()
            .is_file()
    );
    assert!(untouched(&elsewhere));
}

#[test]
fn a_removal_after_a_link_was_swapped_in_above_takes_nothing_outside() {
    let (dir, root, elsewhere) = project("race-remove-above");
    let aside = dir.path().join("aside");
    let swap = || {
        std::fs::rename(root.join("config"), &aside).unwrap();
        symlink(&elsewhere, root.join("config")).unwrap();
    };

    let removed = remove(&Directory::new(&root), &below("config/kept.json"), &swap);

    assert_eq!(removed, Ok(true));
    assert!(!aside.join("kept.json").exists());
    assert!(untouched(&elsewhere));
}

#[test]
fn a_link_at_a_directory_s_name_or_on_its_way_is_neither_taken_away_nor_followed() {
    let (dir, root, elsewhere) = project("remove-directory-link");
    let hollow = dir.path().join("hollow");
    std::fs::create_dir_all(hollow.join("inner")).unwrap();
    symlink(&hollow, root.join("linked")).unwrap();
    let files = Directory::new(&root);

    for at in ["linked", "linked/inner"] {
        let refused = files.remove_directory_blocking(&below(at)).unwrap_err();
        assert_eq!(refused.reason(), FilesErrorKind::Escaped, "{at}: {refused}");
    }

    assert!(std::fs::symlink_metadata(root.join("linked")).is_ok());
    assert!(hollow.join("inner").is_dir());
    assert!(untouched(&elsewhere));
}

#[test]
fn a_directory_taken_away_after_a_link_was_swapped_in_above_is_the_one_reached() {
    let (dir, root, elsewhere) = project("race-remove-directory-above");
    std::fs::create_dir(root.join("config/empty")).unwrap();
    let aside = dir.path().join("aside");
    let swap = || {
        std::fs::rename(root.join("config"), &aside).unwrap();
        symlink(&elsewhere, root.join("config")).unwrap();
    };

    let removed = remove_directory(&Directory::new(&root), &below("config/empty"), &swap);

    assert_eq!(removed, Ok(true));
    assert_eq!(names(&aside), ["kept.json"]);
    assert!(untouched(&elsewhere));
}

#[test]
fn a_file_that_grew_past_the_bound_after_its_directory_was_reached_is_refused() {
    let (_dir, root, _elsewhere) = project("growing");
    let grow = || std::fs::write(root.join("config/kept.json"), "state grown long").unwrap();

    let refused = read(&Directory::new(&root), &below("config/kept.json"), 5, &grow);

    assert_eq!(refused.unwrap_err().reason(), FilesErrorKind::TooLarge);
}

/// A write of `config/kept.json` below `root`, through `calls`.
fn written_through(root: &Path, calls: &Calls<'_>) -> Result<(), lunarlight_files::FilesError> {
    written(
        &Directory::new(root),
        &below("config/kept.json"),
        b"ours",
        Kept::OWNER,
        &|| (),
        calls,
    )
}

#[test]
fn a_hidden_name_already_taken_is_passed_over_for_the_next() {
    let (_dir, root, _elsewhere) = project("taken-once");
    let tried = Cell::new(0_u32);
    let create = |here: &_, name: &OsStr, mode| {
        tried.set(tried.get() + 1);
        if tried.get() == 1 {
            Err(Errno::EXIST)
        } else {
            (SYSTEM.create)(here, name, mode)
        }
    };

    written_through(
        &root,
        &Calls {
            create: &create,
            ..SYSTEM
        },
    )
    .unwrap();

    assert_eq!(tried.get(), 2);
    assert_eq!(
        std::fs::read(root.join("config/kept.json")).unwrap(),
        b"ours"
    );
    assert_eq!(names(&root.join("config")), ["kept.json"]);
}

#[test]
fn a_write_whose_every_hidden_name_is_taken_gives_up() {
    let (_dir, root, _elsewhere) = project("taken-always");
    let tried = Cell::new(0_u32);
    let create = |_: &_, _: &OsStr, _| {
        tried.set(tried.get() + 1);
        Err(Errno::EXIST)
    };

    let refused = written_through(
        &root,
        &Calls {
            create: &create,
            ..SYSTEM
        },
    )
    .unwrap_err();

    assert_eq!(refused.reason(), FilesErrorKind::Refused, "{refused}");
    assert_eq!(tried.get(), MOST_ATTEMPTS + 1);
    assert_eq!(
        std::fs::read(root.join("config/kept.json")).unwrap(),
        b"state"
    );
}

#[test]
fn a_file_that_cannot_be_given_its_mode_is_taken_away_unwritten() {
    let (_dir, root, _elsewhere) = project("unmoded");
    let fchmod = |_: &_, _| Err(Errno::PERM);

    let refused = written_through(
        &root,
        &Calls {
            fchmod: &fchmod,
            ..SYSTEM
        },
    )
    .unwrap_err();

    assert_eq!(refused.reason(), FilesErrorKind::Refused, "{refused}");
    assert_eq!(
        std::fs::read(root.join("config/kept.json")).unwrap(),
        b"state"
    );
    assert_eq!(names(&root.join("config")), ["kept.json"]);
}

#[test]
fn a_file_that_cannot_be_written_is_taken_away_and_leaves_the_old_one() {
    let (_dir, root, _elsewhere) = project("unwritten");
    // Opened to be read alone, so that the platform refuses to write to it.
    let create = |here: &OwnedFd, name: &OsStr, mode| {
        (SYSTEM.create)(here, name, mode)?;
        openat(here, name, READING, Mode::empty())
    };

    let refused = written_through(
        &root,
        &Calls {
            create: &create,
            ..SYSTEM
        },
    )
    .unwrap_err();

    assert_eq!(refused.reason(), FilesErrorKind::Refused, "{refused}");
    assert_eq!(
        std::fs::read(root.join("config/kept.json")).unwrap(),
        b"state"
    );
    assert_eq!(names(&root.join("config")), ["kept.json"]);
}

#[test]
fn a_directory_that_cannot_be_flushed_is_named_with_the_file_in_place() {
    let (_dir, root, _elsewhere) = project("unflushed");
    let fsync = |_: &_| Err(Errno::IO);

    let refused = written_through(
        &root,
        &Calls {
            fsync: &fsync,
            ..SYSTEM
        },
    )
    .unwrap_err();

    assert_eq!(refused.reason(), FilesErrorKind::Unflushed, "{refused}");
    assert!(
        refused
            .to_string()
            .contains("its directory was not flushed"),
        "{refused}"
    );
    assert_eq!(
        std::fs::read(root.join("config/kept.json")).unwrap(),
        b"ours"
    );
}

#[test]
fn emlink_is_an_escape_where_the_system_answers_a_link_with_it_and_a_refusal_elsewhere() {
    let path = below("config/kept.json");
    assert_eq!(
        opened_where(true, &path, Errno::MLINK).reason(),
        FilesErrorKind::Escaped
    );
    assert_eq!(
        opened_where(false, &path, Errno::MLINK).reason(),
        FilesErrorKind::Refused
    );
    assert_eq!(
        opened_where(true, &path, Errno::NOENT).reason(),
        FilesErrorKind::Absent
    );
    assert_eq!(
        opened_where(true, &path, Errno::LOOP).reason(),
        FilesErrorKind::Escaped
    );
}

#[test]
fn a_step_the_system_said_would_wait_or_was_cut_short_is_unavailable() {
    let path = below("state/kept");
    for (errno, reason) in [
        (Errno::AGAIN, FilesErrorKind::Unavailable),
        (Errno::INTR, FilesErrorKind::Unavailable),
        (Errno::TIMEDOUT, FilesErrorKind::Unavailable),
        (Errno::ACCESS, FilesErrorKind::Refused),
        (Errno::NOENT, FilesErrorKind::Absent),
        (Errno::LOOP, FilesErrorKind::Escaped),
    ] {
        let refused = super::refused(&path, errno);
        assert_eq!(refused.reason(), reason, "{errno:?}");
        assert_eq!(refused.path(), "state/kept");
    }
}

#[test]
fn a_file_that_still_has_its_hidden_name_is_read_and_one_linked_to_elsewhere_is_not() {
    let (_dir, root, elsewhere) = project("landing");
    let config = root.join("config");
    let hidden = config.join(".kept.json.notes.1.2.writing");
    std::fs::hard_link(config.join("kept.json"), &hidden).unwrap();
    let files = Directory::new(&root);
    let at = below("config/kept.json");
    let shared = |bits| {
        let bits = std::os::unix::fs::PermissionsExt::from_mode(bits);
        std::fs::set_permissions(&config, bits).unwrap();
    };
    // Where others may put a name there, one could be counted as hidden and be
    // taken away before the file's names are: neither name is let pass.
    for bits in [0o775, 0o757] {
        shared(bits);
        let refused = files.read_blocking(&at, 8).unwrap_err();
        assert_eq!(refused.detail(), "it has more than one name", "{bits:o}");
    }
    shared(0o755);
    assert_eq!(files.read_blocking(&at, 8), Ok(Some(b"state".to_vec())));
    // And none is where the file is to be written over.
    let refused = files.overwrite_blocking(&at, b"over").unwrap_err();
    assert_eq!(refused.detail(), "it has more than one name");
    // By its hidden name it is no file of anybody's yet.
    let by_hidden = files.read_blocking(&below("config/.kept.json.notes.1.2.writing"), 8);
    assert_eq!(by_hidden.unwrap_err().reason(), FilesErrorKind::Escaped);
    // Another name that is not hidden is one too many.
    std::fs::hard_link(config.join("kept.json"), root.join("second")).unwrap();
    let refused = files.read_blocking(&at, 8).unwrap_err();
    assert_eq!(refused.detail(), "it has more than one name");

    // A secret elsewhere keeps its own name, whatever is linked to it here.
    std::fs::hard_link(elsewhere.join("kept.json"), config.join("a")).unwrap();
    let disguised = config.join(".a._.1.2.writing");
    std::fs::hard_link(elsewhere.join("kept.json"), &disguised).unwrap();
    for name in ["config/a", "config/.a._.1.2.writing"] {
        let refused = files.read_blocking(&below(name), 64).unwrap_err();
        assert_eq!(refused.reason(), FilesErrorKind::Escaped, "{name}");
    }
    // And a hidden name of another file counts for nothing.
    std::fs::hard_link(elsewhere.join("kept.json"), config.join("b")).unwrap();
    std::fs::remove_file(&disguised).unwrap();
    std::fs::write(&disguised, "another").unwrap();
    std::fs::remove_file(config.join("a")).unwrap();
    let refused = files.read_blocking(&below("config/b"), 64).unwrap_err();
    assert_eq!(refused.reason(), FilesErrorKind::Escaped);
}

#[test]
fn a_file_is_written_over_where_it_stands_and_keeps_all_but_what_it_holds() {
    let (_dir, root, elsewhere) = project("overwrite");
    let kept = root.join("config/kept.json");
    let before = std::fs::metadata(&kept).unwrap();
    std::fs::set_permissions(&kept, std::os::unix::fs::PermissionsExt::from_mode(0o640)).unwrap();
    let files = Directory::new(&root);
    let at = below("config/kept.json");
    for contents in [&b"a longer state"[..], b"short", b""] {
        assert_eq!(files.overwrite_blocking(&at, contents), Ok(true));
        assert_eq!(std::fs::read(&kept).unwrap(), contents);
    }
    assert_eq!(std::fs::metadata(&kept).unwrap().ino(), before.ino());
    assert_eq!(mode(&kept), 0o640);

    symlink(elsewhere.join("kept.json"), root.join("pointer")).unwrap();
    symlink(&elsewhere, root.join("linked")).unwrap();
    std::fs::hard_link(elsewhere.join("kept.json"), root.join("second")).unwrap();
    for name in ["pointer", "linked/kept.json", "second"] {
        let refused = files.overwrite_blocking(&below(name), b"x").unwrap_err();
        assert_eq!(refused.reason(), FilesErrorKind::Escaped, "{name}");
    }
    assert!(untouched(&elsewhere));
    pipe(&root.join("pipe"));
    assert!(files.overwrite_blocking(&below("pipe"), b"x").is_err());
    assert_eq!(files.overwrite_blocking(&below("absent"), b"x"), Ok(false));
    assert!(!root.join("absent").exists());
}

#[test]
fn a_write_flushes_each_directory_it_made_and_says_where_one_was_not() {
    let (_dir, root, _elsewhere) = project("write-way");
    let unflushed = |failing: &'static str| {
        let at = std::fs::metadata(&root).unwrap().ino();
        let fsync = move |here: &OwnedFd| {
            let is_root = rustix::fs::fstat(here)?.st_ino == at;
            if is_root == (failing == "root") {
                Err(Errno::IO)
            } else {
                Ok(())
            }
        };
        let calls = Calls {
            fsync: &fsync,
            ..SYSTEM
        };
        let path = below(&format!("{failing}/new"));
        let files = Directory::new(&root);
        written(&files, &path, b"x", Kept::OWNER, &|| (), &calls)
    };
    for failing in ["root", "last"] {
        let refused = unflushed(failing).unwrap_err();
        assert_eq!(refused.reason(), FilesErrorKind::Unflushed, "{failing}");
        assert_eq!(std::fs::read(root.join(failing).join("new")).unwrap(), b"x");
    }
}

#[test]
fn a_removal_is_flushed_and_one_that_is_not_is_said_once_it_is_done() {
    let (_dir, root, _elsewhere) = project("remove-flushed");
    let files = Directory::new(&root);
    let flushed = std::cell::Cell::new(0_u32);
    let counts = |_: &_| {
        flushed.set(flushed.get() + 1);
        Ok(())
    };
    let fails = |_: &_| Err(Errno::IO);
    let (counting, failing) = (
        Calls {
            fsync: &counts,
            ..SYSTEM
        },
        Calls {
            fsync: &fails,
            ..SYSTEM
        },
    );
    let take =
        |path: &str, how, calls: &Calls<'_>| removed(&files, &below(path), how, &|| (), calls);
    for (path, how) in [
        ("file", AtFlags::empty()),
        ("directory", AtFlags::REMOVEDIR),
    ] {
        let make = || {
            if how == AtFlags::REMOVEDIR {
                std::fs::create_dir(root.join(path)).unwrap();
            } else {
                std::fs::write(root.join(path), "x").unwrap();
            }
        };
        flushed.set(0);
        make();
        assert_eq!(take(path, how, &counting), Ok(true), "{path}");
        assert_eq!(take(path, how, &counting), Ok(false), "{path}");
        assert_eq!(flushed.get(), 1, "{path}");
        make();
        let refused = take(path, how, &failing).unwrap_err();
        assert_eq!(refused.reason(), FilesErrorKind::Unflushed, "{path}");
        assert!(!root.join(path).exists(), "{path}");
        assert_eq!(take(path, how, &failing), Ok(false), "{path}");
    }
}
