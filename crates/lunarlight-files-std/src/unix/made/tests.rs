use std::cell::Cell;
use std::ffi::OsStr;
use std::io::{Read as _, Write as _};
use std::os::unix::fs::{MetadataExt as _, symlink};
use std::path::Path;

use lunarlight_files::{FilesError, FilesErrorKind, Kept};
use rustix::fd::OwnedFd;
use rustix::fs::fstat;
use rustix::io::Errno;

use super::{create, create_open, created_new, make_directory, opened_new, rename, renamed, taken};
use crate::Directory;
use crate::below_itself;
use crate::tests::{below, claimed, names, project, scratch, untouched};
use crate::unix::tests::{mode, pipe};
use crate::unix::{Calls, SYSTEM};

fn reason<T: std::fmt::Debug>(answered: Result<T, FilesError>) -> FilesErrorKind {
    answered.unwrap_err().reason()
}

/// Whether `here` is the directory at `path`.
fn is(here: &OwnedFd, path: &Path) -> bool {
    let looked = fstat(here).unwrap();
    let at = rustix::fs::stat(path).unwrap();
    looked.st_dev == at.st_dev && looked.st_ino == at.st_ino
}

#[test]
fn a_file_is_made_only_where_none_is_and_what_is_there_is_left() {
    let (_dir, root, _elsewhere) = project("create");
    let files = Directory::new(&root);
    let at = below("made/deep/claim");

    assert_eq!(files.create_blocking(&at, b"first", Kept::OWNER), Ok(true));
    assert_eq!(
        files.create_blocking(&at, b"second", Kept::OWNER),
        Ok(false)
    );

    assert_eq!(
        std::fs::read(root.join("made/deep/claim")).unwrap(),
        b"first"
    );
    assert_eq!(names(&root.join("made/deep")), ["claim"], "no hidden file");
    assert_eq!(
        files.create_blocking(&below("config/kept.json"), b"ours", Kept::OWNER),
        Ok(false)
    );
    assert_eq!(
        std::fs::read(root.join("config/kept.json")).unwrap(),
        b"state"
    );
    assert_eq!(names(&root.join("config")), ["kept.json"]);
}

#[test]
fn a_file_made_new_and_the_directories_made_for_it_have_their_modes_exactly() {
    let dir = scratch("create-modes");
    let files = Directory::new(dir.path());
    files
        .create_blocking(&below("private/kept"), b"x", Kept::OWNER)
        .unwrap();
    let wide = Kept::SHARED
        .with_file_mode(0o664)
        .with_directory_mode(0o775);
    files
        .create_blocking(&below("shared/kept"), b"x", wide)
        .unwrap();
    assert_eq!(mode(&dir.path().join("private")), 0o700);
    assert_eq!(mode(&dir.path().join("private/kept")), 0o600);
    assert_eq!(mode(&dir.path().join("shared")), 0o775);
    assert_eq!(mode(&dir.path().join("shared/kept")), 0o664);
}

#[test]
fn a_file_made_new_makes_no_directory_where_it_is_not_to() {
    let dir = scratch("create-unmade");
    let files = Directory::new(dir.path());
    let unmade = files.create_blocking(&below("missing/kept"), b"x", Kept::OWNER.making(false));
    assert_eq!(reason(unmade), FilesErrorKind::Absent);
    assert!(!dir.path().join("missing").exists());
}

#[test]
fn a_link_or_a_directory_at_the_name_is_something_there_and_is_left() {
    let (_dir, root, elsewhere) = project("create-link");
    symlink(elsewhere.join("kept.json"), root.join("pointer")).unwrap();
    symlink(elsewhere.join("never-made"), root.join("dangling")).unwrap();
    let files = Directory::new(&root);

    for name in ["pointer", "dangling", "config"] {
        assert_eq!(
            files.create_blocking(&below(name), b"ours", Kept::OWNER),
            Ok(false),
            "{name}"
        );
    }

    assert!(untouched(&elsewhere));
    assert!(root.join("pointer").is_symlink() && root.join("dangling").is_symlink());
    assert_eq!(names(&root), ["config", "dangling", "pointer"]);
}

#[test]
fn a_link_on_the_way_refuses_a_file_made_new() {
    let (_dir, root, elsewhere) = project("create-through-link");
    symlink(&elsewhere, root.join("linked")).unwrap();
    let files = Directory::new(&root);
    let through = files.create_blocking(&below("linked/claim"), b"x", Kept::SHARED);
    assert_eq!(reason(through), FilesErrorKind::Escaped);
    let deeper = files.create_blocking(&below("config/kept.json/claim"), b"x", Kept::SHARED);
    assert_eq!(reason(deeper), FilesErrorKind::Escaped);
    assert!(untouched(&elsewhere));
}

#[test]
fn a_link_planted_at_the_name_while_making_is_left_and_not_written_through() {
    let (_dir, root, elsewhere) = project("create-race-name");
    let plant = || symlink(elsewhere.join("kept.json"), root.join("config/claim")).unwrap();

    let made = create(
        &Directory::new(&root),
        &below("config/claim"),
        b"ours",
        Kept::OWNER,
        &plant,
    );

    assert_eq!(made, Ok(false));
    assert!(root.join("config/claim").is_symlink());
    assert!(untouched(&elsewhere));
    assert_eq!(names(&root.join("config")), ["claim", "kept.json"]);
}

#[test]
fn a_file_made_after_a_link_was_swapped_in_above_lands_where_the_walk_reached() {
    let (dir, root, elsewhere) = project("create-race-above");
    let aside = dir.path().join("aside");
    let swap = || {
        std::fs::rename(root.join("config"), &aside).unwrap();
        symlink(&elsewhere, root.join("config")).unwrap();
    };

    let made = create(
        &Directory::new(&root),
        &below("config/claim"),
        b"ours",
        Kept::OWNER,
        &swap,
    );

    assert_eq!(made, Ok(true));
    assert_eq!(std::fs::read(aside.join("claim")).unwrap(), b"ours");
    assert!(untouched(&elsewhere));
}

#[test]
fn of_many_makers_at_once_one_wins_and_its_file_is_whole() {
    let dir = scratch("create-many");
    let files = Directory::new(dir.path());
    let at = below("claim");
    let won = std::thread::scope(|scope| {
        let makers: Vec<_> = (0..8_u8)
            .map(|maker| {
                let (files, at) = (&files, &at);
                scope.spawn(move || {
                    let contents = vec![b'a' + maker; 1 << 16];
                    files.create_blocking(at, &contents, Kept::OWNER).unwrap()
                })
            })
            .collect();
        makers
            .into_iter()
            .map(|maker| maker.join().unwrap())
            .filter(|won| *won)
            .count()
    });
    assert_eq!(won, 1);
    let held = std::fs::read(dir.path().join("claim")).unwrap();
    assert_eq!(held.len(), 1 << 16);
    assert!(held.iter().all(|byte| *byte == held[0]));
    assert_eq!(names(dir.path()), ["claim"]);
}

/// A file made new at `config/claim` below `root`, through `calls`.
fn created_through(root: &Path, calls: &Calls<'_>) -> Result<bool, FilesError> {
    claimed(root, calls, created_new)
}

/// What a file system without the rename that refuses to replace answers.
fn unplaced(_: &OwnedFd, _: &OsStr, _: &OwnedFd, _: &OsStr) -> rustix::io::Result<()> {
    Err(Errno::INVAL)
}

/// What one without hard links answers, on Linux.
fn unlinked(_: &OwnedFd, _: &OsStr, _: &OwnedFd, _: &OsStr) -> rustix::io::Result<()> {
    Err(Errno::PERM)
}

/// A file system that has neither.
const BARE: Calls<'static> = Calls {
    place: &unplaced,
    link: &unlinked,
    ..SYSTEM
};

#[test]
fn a_file_is_made_new_on_every_file_system_and_what_is_there_is_left() {
    for calls in [
        Calls {
            place: &unplaced,
            ..SYSTEM
        },
        BARE,
    ] {
        let (_dir, root, elsewhere) = project("create-fallen-back");
        assert_eq!(created_through(&root, &calls), Ok(true));
        let claim = root.join("config/claim");
        assert_eq!(std::fs::read(&claim).unwrap(), b"ours");
        assert_eq!(mode(&claim), 0o600);
        assert_eq!(std::fs::metadata(&claim).unwrap().nlink(), 1);
        assert_eq!(names(&root.join("config")), ["claim", "kept.json"]);

        std::fs::write(&claim, "theirs").unwrap();
        assert_eq!(created_through(&root, &calls), Ok(false));
        assert_eq!(std::fs::read(&claim).unwrap(), b"theirs");

        std::fs::remove_file(&claim).unwrap();
        symlink(elsewhere.join("never-made"), &claim).unwrap();
        assert_eq!(created_through(&root, &calls), Ok(false));
        assert!(claim.is_symlink() && untouched(&elsewhere));

        std::fs::remove_file(&claim).unwrap();
        std::fs::create_dir(&claim).unwrap();
        assert_eq!(created_through(&root, &calls), Ok(false));
        assert_eq!(names(&claim), Vec::<String>::new());
        assert_eq!(names(&root.join("config")), ["claim", "kept.json"]);
    }
}

#[test]
fn a_step_the_platform_refuses_says_so_and_leaves_nothing() {
    let (_dir, root, _elsewhere) = project("create-refused");
    let place = |_: &_, _: &OsStr, _: &_, _: &OsStr| Err(Errno::IO);
    let refused = created_through(
        &root,
        &Calls {
            place: &place,
            ..SYSTEM
        },
    )
    .unwrap_err();
    assert_eq!(refused.reason(), FilesErrorKind::Refused, "{refused}");
    assert_eq!(names(&root.join("config")), ["kept.json"]);
}

#[test]
fn a_file_made_new_whose_directory_cannot_be_flushed_is_named_in_place() {
    let (_dir, root, _elsewhere) = project("create-unflushed");
    let fsync = |_: &_| Err(Errno::IO);
    let refused = created_through(
        &root,
        &Calls {
            fsync: &fsync,
            ..SYSTEM
        },
    )
    .unwrap_err();
    assert_eq!(refused.reason(), FilesErrorKind::Unflushed);
    assert!(
        refused
            .detail()
            .starts_with("its directory was not flushed: "),
        "{refused}"
    );
    assert_eq!(std::fs::read(root.join("config/claim")).unwrap(), b"ours");
}

#[test]
fn a_name_taken_is_not_flushed_for() {
    let (_dir, root, _elsewhere) = project("create-taken-unflushed");
    std::fs::write(root.join("config/claim"), "theirs").unwrap();
    let flushed = Cell::new(0_u32);
    let fsync = |_: &_| {
        flushed.set(flushed.get() + 1);
        Ok(())
    };
    let made = created_through(
        &root,
        &Calls {
            fsync: &fsync,
            ..SYSTEM
        },
    );
    assert_eq!(made, Ok(false));
    assert_eq!(flushed.get(), 0);
}

#[test]
fn each_answer_of_the_step_is_read_as_taken_or_refused() {
    let path = below("config/claim");
    assert_eq!(taken(&path, Ok(7)), Ok(Some(7)));
    assert_eq!(taken::<()>(&path, Err(Errno::EXIST)), Ok(None));
    assert_eq!(taken::<()>(&path, Err(Errno::NOTEMPTY)), Ok(None));
    for (errno, why) in [
        (Errno::INVAL, FilesErrorKind::Refused),
        (Errno::ACCESS, FilesErrorKind::Refused),
        (Errno::NOENT, FilesErrorKind::Absent),
        (Errno::LOOP, FilesErrorKind::Escaped),
    ] {
        assert_eq!(reason(taken::<()>(&path, Err(errno))), why, "{errno:?}");
    }
}

#[test]
fn a_handle_is_handed_back_for_a_file_made_new_and_none_where_one_is() {
    let (_dir, root, elsewhere) = project("open");
    symlink(elsewhere.join("kept.json"), root.join("pointer")).unwrap();
    let files = Directory::new(&root);
    let at = below("streamed/big.tar");

    let mut handle = files.create_open(&at, Kept::OWNER).unwrap().unwrap();
    handle.write_all(b"part one, ").unwrap();
    handle.write_all(b"part two").unwrap();
    drop(handle);

    assert_eq!(
        std::fs::read(root.join("streamed/big.tar")).unwrap(),
        b"part one, part two"
    );
    assert_eq!(mode(&root.join("streamed")), 0o700);
    assert_eq!(mode(&root.join("streamed/big.tar")), 0o600);
    assert!(files.create_open(&at, Kept::OWNER).unwrap().is_none());
    assert!(
        files
            .create_open(&below("pointer"), Kept::OWNER)
            .unwrap()
            .is_none()
    );
    assert!(
        files
            .create_open(&below("config"), Kept::OWNER)
            .unwrap()
            .is_none()
    );
    assert!(untouched(&elsewhere));
    assert_eq!(names(&root.join("streamed")), ["big.tar"]);
}

#[test]
fn a_handle_reads_back_what_was_written_through_it_and_has_its_mode_exactly() {
    let dir = scratch("open-mode");
    let files = Directory::new(dir.path());
    let wide = Kept::SHARED.with_file_mode(0o666);
    let mut handle = files.create_open(&below("kept"), wide).unwrap().unwrap();
    handle.write_all(b"kept").unwrap();
    std::io::Seek::rewind(&mut handle).unwrap();
    let mut held = String::new();
    handle.read_to_string(&mut held).unwrap();
    assert_eq!(held, "kept");
    assert_eq!(
        mode(&dir.path().join("kept")),
        0o666,
        "wider than the umask"
    );
}

#[test]
fn a_handle_is_refused_through_a_link_and_where_no_directory_is_made() {
    let (_dir, root, elsewhere) = project("open-refused");
    symlink(&elsewhere, root.join("linked")).unwrap();
    let files = Directory::new(&root);
    assert_eq!(
        reason(files.create_open(&below("linked/new"), Kept::SHARED)),
        FilesErrorKind::Escaped
    );
    assert_eq!(
        reason(files.create_open(&below("missing/new"), Kept::SHARED.making(false))),
        FilesErrorKind::Absent
    );
    assert!(untouched(&elsewhere));
}

#[test]
fn a_link_planted_at_the_name_while_opening_is_left_and_not_opened() {
    let (_dir, root, elsewhere) = project("open-race");
    let plant = || symlink(elsewhere.join("kept.json"), root.join("config/new")).unwrap();
    let opened = create_open(
        &Directory::new(&root),
        &below("config/new"),
        Kept::OWNER,
        &plant,
    );
    assert!(opened.unwrap().is_none());
    assert!(untouched(&elsewhere));
}

#[test]
fn a_handle_whose_file_cannot_be_given_its_mode_is_taken_away() {
    let (_dir, root, _elsewhere) = project("open-unmoded");
    let fchmod = |_: &_, _| Err(Errno::PERM);
    let refused = opened_new(
        &Directory::new(&root),
        &below("config/new"),
        Kept::OWNER,
        &|| (),
        &Calls {
            fchmod: &fchmod,
            ..SYSTEM
        },
    );
    assert_eq!(reason(refused), FilesErrorKind::Refused);
    assert_eq!(names(&root.join("config")), ["kept.json"]);
}

#[test]
fn a_handle_the_platform_refuses_to_make_says_so() {
    let (_dir, root, _elsewhere) = project("open-denied");
    let create = |_: &_, _: &OsStr, _| Err(Errno::ACCESS);
    let refused = opened_new(
        &Directory::new(&root),
        &below("config/new"),
        Kept::OWNER,
        &|| (),
        &Calls {
            create: &create,
            ..SYSTEM
        },
    );
    assert_eq!(reason(refused), FilesErrorKind::Refused);
}

#[test]
fn a_directory_is_made_once_with_its_mode_exactly_and_left_where_it_is() {
    let dir = scratch("mkdir");
    let files = Directory::new(dir.path());
    let wide = Kept::SHARED.with_directory_mode(0o775);

    assert_eq!(files.make_directory_blocking(&below("a/b"), wide), Ok(true));
    assert_eq!(
        files.make_directory_blocking(&below("a/b"), Kept::OWNER),
        Ok(false)
    );
    assert_eq!(
        files.make_directory_blocking(&below("a"), Kept::OWNER),
        Ok(false)
    );

    assert_eq!(mode(&dir.path().join("a")), 0o775, "wider than the umask");
    assert_eq!(mode(&dir.path().join("a/b")), 0o775, "kept as it was made");
    assert_eq!(
        files.make_directory_blocking(&below("private"), Kept::OWNER),
        Ok(true)
    );
    assert_eq!(mode(&dir.path().join("private")), 0o700);
}

#[test]
fn a_directory_is_made_at_its_name_whatever_is_said_of_the_way() {
    let dir = scratch("mkdir-unmaking");
    let files = Directory::new(dir.path());
    let unmaking = Kept::OWNER.making(false);
    assert_eq!(
        reason(files.make_directory_blocking(&below("missing/made"), unmaking)),
        FilesErrorKind::Absent
    );
    assert!(!dir.path().join("missing").exists());
    assert_eq!(
        files.make_directory_blocking(&below("made"), unmaking),
        Ok(true)
    );
    assert_eq!(
        files.make_directory_blocking(&below("made/deeper"), unmaking),
        Ok(true)
    );
    assert!(dir.path().join("made/deeper").is_dir());
}

#[test]
fn no_directory_is_made_where_a_file_or_a_link_stands_or_through_either() {
    let (_dir, root, elsewhere) = project("mkdir-refused");
    symlink(&elsewhere, root.join("linked")).unwrap();
    let files = Directory::new(&root);
    for at in [
        "config/kept.json",
        "config/kept.json/below",
        "linked",
        "linked/below",
    ] {
        assert_eq!(
            reason(files.make_directory_blocking(&below(at), Kept::SHARED)),
            FilesErrorKind::Escaped,
            "{at}"
        );
    }
    assert!(untouched(&elsewhere));
    assert_eq!(
        std::fs::read(root.join("config/kept.json")).unwrap(),
        b"state"
    );
}

#[test]
fn a_link_planted_at_the_name_while_making_a_directory_is_refused() {
    let (_dir, root, elsewhere) = project("mkdir-race");
    let plant = || symlink(&elsewhere, root.join("config/made")).unwrap();
    let made = make_directory(
        &Directory::new(&root),
        &below("config/made"),
        Kept::OWNER,
        &plant,
    );
    assert_eq!(reason(made), FilesErrorKind::Escaped);
    assert!(untouched(&elsewhere));
}

#[test]
fn a_directory_asked_to_be_the_writers_own_refuses_somebody_elses() {
    if rustix::process::geteuid().is_root() {
        return;
    }
    // `/usr` is the system's, below a root that is the system's too.
    let made = Directory::new("/").make_directory_blocking(&below("usr"), Kept::OWNER);
    assert_eq!(reason(made), FilesErrorKind::NotOwned);
    assert_eq!(
        Directory::new("/").make_directory_blocking(&below("usr"), Kept::SHARED),
        Ok(false)
    );
}

#[test]
fn a_file_is_moved_to_a_name_nothing_stands_at() {
    let (_dir, root, _elsewhere) = project("move");
    let files = Directory::new(&root);
    let wide = Kept::SHARED.with_directory_mode(0o775);

    let moved = files.rename_blocking(&below("config/kept.json"), &below("moved/to/kept"), wide);

    assert_eq!(moved, Ok(true));
    assert_eq!(std::fs::read(root.join("moved/to/kept")).unwrap(), b"state");
    assert!(!root.join("config/kept.json").exists());
    assert_eq!(mode(&root.join("moved")), 0o775);
    assert_eq!(names(&root.join("moved/to")), ["kept"]);
    assert_eq!(names(&root.join("config")), Vec::<String>::new());
}

#[test]
fn a_directory_is_moved_with_what_it_holds() {
    let (_dir, root, _elsewhere) = project("move-directory");
    let files = Directory::new(&root);
    assert_eq!(
        files.rename_blocking(&below("config"), &below("settings"), Kept::OWNER),
        Ok(true)
    );
    assert_eq!(
        std::fs::read(root.join("settings/kept.json")).unwrap(),
        b"state"
    );
    assert_eq!(names(&root), ["settings"]);
}

#[test]
fn nothing_is_moved_over_what_stands_at_the_new_name() {
    let (_dir, root, elsewhere) = project("move-taken");
    std::fs::write(root.join("other"), "other").unwrap();
    std::fs::create_dir(root.join("empty")).unwrap();
    symlink(elsewhere.join("kept.json"), root.join("pointer")).unwrap();
    let files = Directory::new(&root);
    let from = below("config/kept.json");

    for taken in ["other", "empty", "config", "pointer", "config/kept.json"] {
        assert_eq!(
            files.rename_blocking(&from, &below(taken), Kept::OWNER),
            Ok(false),
            "{taken}"
        );
    }

    assert_eq!(
        std::fs::read(root.join("config/kept.json")).unwrap(),
        b"state"
    );
    assert_eq!(std::fs::read(root.join("other")).unwrap(), b"other");
    assert_eq!(names(&root.join("empty")), Vec::<String>::new());
    assert!(root.join("pointer").is_symlink());
    assert!(untouched(&elsewhere));
}

#[test]
fn what_is_not_there_is_not_moved() {
    let (_dir, root, _elsewhere) = project("move-absent");
    let files = Directory::new(&root);
    for from in ["config/absent", "nowhere/absent"] {
        let moved = files.rename_blocking(&below(from), &below("made/to"), Kept::OWNER);
        assert_eq!(reason(moved), FilesErrorKind::Absent, "{from}");
    }
    assert!(!root.join("made").exists(), "no directory is made for it");
    let unmade = files.rename_blocking(
        &below("config/kept.json"),
        &below("missing/kept"),
        Kept::OWNER.making(false),
    );
    assert_eq!(reason(unmade), FilesErrorKind::Absent);
    assert!(root.join("config/kept.json").is_file());
}

#[test]
fn a_link_or_a_pipe_is_not_moved_and_nothing_is_moved_through_a_link() {
    let (_dir, root, elsewhere) = project("move-link");
    symlink(elsewhere.join("kept.json"), root.join("pointer")).unwrap();
    symlink(&elsewhere, root.join("linked")).unwrap();
    pipe(&root.join("pipe"));
    let files = Directory::new(&root);
    let kept = below("config/kept.json");

    let link = files
        .rename_blocking(&below("pointer"), &below("moved"), Kept::OWNER)
        .unwrap_err();
    assert_eq!(
        (link.reason(), link.detail()),
        (FilesErrorKind::Escaped, "a link stands at its name")
    );
    let other = files
        .rename_blocking(&below("pipe"), &below("moved"), Kept::OWNER)
        .unwrap_err();
    assert_eq!(
        (other.reason(), other.detail()),
        (
            FilesErrorKind::Escaped,
            "it is neither a plain file nor a directory"
        )
    );
    for (from, to) in [
        ("linked/kept.json", "moved"),
        ("config/kept.json", "linked/stolen"),
    ] {
        let moved = files.rename_blocking(&below(from), &below(to), Kept::SHARED);
        assert_eq!(reason(moved), FilesErrorKind::Escaped, "{from} to {to}");
    }

    assert!(untouched(&elsewhere));
    assert!(!root.join("moved").exists());
    assert_eq!(files.read_blocking(&kept, 8), Ok(Some(b"state".to_vec())));
}

#[test]
fn a_directory_is_not_moved_into_itself() {
    let (_dir, root, _elsewhere) = project("move-inside");
    let files = Directory::new(&root);
    let inside = files
        .rename_blocking(
            &below("config"),
            &below("config/deeper/config"),
            Kept::OWNER,
        )
        .unwrap_err();
    assert_eq!(inside.reason(), FilesErrorKind::Refused);
    assert_eq!(inside.detail(), "a directory is not moved into itself");
    assert_eq!(names(&root.join("config")), ["kept.json"]);

    assert!(below_itself(&below("a"), &below("a/b")));
    assert!(below_itself(&below("a/b"), &below("a/b/c/d")));
    assert!(!below_itself(&below("a/b"), &below("a/b")));
    assert!(!below_itself(&below("a/b"), &below("a")));
    assert!(!below_itself(&below("a/b"), &below("a/c/d")));
    assert!(!below_itself(&below("a"), &below("b/c")));
}

#[test]
fn a_link_swapped_in_for_what_is_moved_is_put_back_and_never_lands() {
    let (dir, root, elsewhere) = project("move-race-link");
    let aside = dir.path().join("aside.json");
    let swap = || {
        std::fs::rename(root.join("config/kept.json"), &aside).unwrap();
        symlink(elsewhere.join("kept.json"), root.join("config/kept.json")).unwrap();
    };

    let moved = rename(
        &Directory::new(&root),
        &below("config/kept.json"),
        &below("landed/kept.json"),
        Kept::OWNER,
        &swap,
    )
    .unwrap_err();

    assert_eq!(moved.reason(), FilesErrorKind::Escaped);
    assert_eq!(
        moved.detail(),
        "something else was put at its name as it was moved"
    );
    assert_eq!(names(&root.join("landed")), Vec::<String>::new());
    assert!(root.join("config/kept.json").is_symlink(), "put back");
    assert!(untouched(&elsewhere));
}

#[test]
fn another_file_swapped_in_for_what_is_moved_is_put_back_too() {
    let (dir, root, _elsewhere) = project("move-race-file");
    let aside = dir.path().join("aside.json");
    let swap = || {
        std::fs::rename(root.join("config/kept.json"), &aside).unwrap();
        std::fs::write(root.join("config/kept.json"), "theirs").unwrap();
    };

    let moved = rename(
        &Directory::new(&root),
        &below("config/kept.json"),
        &below("landed.json"),
        Kept::OWNER,
        &swap,
    );

    assert_eq!(reason(moved), FilesErrorKind::Escaped);
    assert!(!root.join("landed.json").exists());
    assert_eq!(
        std::fs::read(root.join("config/kept.json")).unwrap(),
        b"theirs"
    );
}

#[test]
fn a_move_after_a_link_was_swapped_in_above_lands_where_the_walk_reached() {
    let (dir, root, elsewhere) = project("move-race-above");
    std::fs::create_dir(root.join("to")).unwrap();
    let aside = dir.path().join("aside");
    let swap = || {
        std::fs::rename(root.join("to"), &aside).unwrap();
        symlink(&elsewhere, root.join("to")).unwrap();
    };

    let moved = rename(
        &Directory::new(&root),
        &below("config/kept.json"),
        &below("to/kept.json"),
        Kept::OWNER,
        &swap,
    );

    assert_eq!(moved, Ok(true));
    assert_eq!(std::fs::read(aside.join("kept.json")).unwrap(), b"state");
    assert!(untouched(&elsewhere));
}

/// A move of `config/kept.json` to `moved/kept.json` below `root`, through
/// `calls`.
fn renamed_through(root: &Path, calls: &Calls<'_>) -> Result<bool, FilesError> {
    renamed(
        &Directory::new(root),
        &below("config/kept.json"),
        &below("moved/kept.json"),
        Kept::OWNER,
        &|| (),
        calls,
    )
}

#[test]
fn a_file_or_a_directory_is_moved_on_every_file_system_and_never_over_anything() {
    for calls in [
        Calls {
            place: &unplaced,
            ..SYSTEM
        },
        BARE,
    ] {
        let (_dir, root, _elsewhere) = project("move-fallen-back");
        let files = Directory::new(&root);
        let moves = |from: &str, to: &str| {
            let (from, to) = (below(from), below(to));
            renamed(&files, &from, &to, Kept::OWNER, &|| (), &calls)
        };
        assert_eq!(moves("config/kept.json", "config/b"), Ok(true));
        assert_eq!(names(&root.join("config")), ["b"]);
        assert_eq!(std::fs::read(root.join("config/b")).unwrap(), b"state");
        assert_eq!(moves("config", "settings"), Ok(true));
        assert_eq!(names(&root), ["settings"]);
        assert_eq!(std::fs::read(root.join("settings/b")).unwrap(), b"state");

        std::fs::write(root.join("other"), "other").unwrap();
        std::fs::create_dir(root.join("empty")).unwrap();
        for (from, to) in [
            ("settings/b", "other"),
            ("settings/b", "empty"),
            ("settings/b", "settings/b"),
            ("settings", "other"),
            ("settings", "empty"),
        ] {
            assert_eq!(moves(from, to), Ok(false), "{from} to {to}");
        }
        assert_eq!(names(&root), ["empty", "other", "settings"]);
        assert_eq!(std::fs::read(root.join("other")).unwrap(), b"other");
        assert_eq!(std::fs::read(root.join("settings/b")).unwrap(), b"state");
    }
}

#[test]
fn a_move_the_platform_refuses_says_so_and_moves_nothing() {
    let (_dir, root, _elsewhere) = project("move-refused");
    let denied = |_: &_, _: &OsStr, _: &_, _: &OsStr| Err(Errno::ACCESS);
    let refused = renamed_through(
        &root,
        &Calls {
            place: &denied,
            ..SYSTEM
        },
    );
    assert_eq!(reason(refused), FilesErrorKind::Refused);
    assert!(root.join("config/kept.json").is_file());
    assert_eq!(names(&root.join("moved")), Vec::<String>::new());
}

#[test]
fn what_was_swapped_in_for_what_is_moved_stays_at_its_name_on_every_file_system() {
    for calls in [
        Calls {
            place: &unplaced,
            ..SYSTEM
        },
        BARE,
    ] {
        let (dir, root, _elsewhere) = project("move-race-fallen-back");
        let aside = dir.path().join("aside.json");
        let swap = || {
            std::fs::rename(root.join("config/kept.json"), &aside).unwrap();
            std::fs::write(root.join("config/kept.json"), "theirs").unwrap();
        };
        let (from, to) = (below("config/kept.json"), below("landed.json"));
        let files = Directory::new(&root);
        let moved = renamed(&files, &from, &to, Kept::OWNER, &swap, &calls);
        assert_eq!(reason(moved), FilesErrorKind::Escaped);
        assert_eq!(names(&root), ["config"]);
        let left = std::fs::read(root.join("config/kept.json")).unwrap();
        assert_eq!(left, b"theirs");
    }
}

#[test]
fn a_file_written_at_the_old_name_while_it_is_moved_by_a_link_stays() {
    let (_dir, root, _elsewhere) = project("move-linked-replaced");
    let old = root.join("config/kept.json");
    let link = |from: &OwnedFd, name: &OsStr, to: &OwnedFd, new: &OsStr| {
        (SYSTEM.link)(from, name, to, new)?;
        std::fs::remove_file(&old).unwrap();
        std::fs::write(&old, "newer").unwrap();
        Ok(())
    };
    let calls = Calls {
        place: &unplaced,
        link: &link,
        ..SYSTEM
    };
    assert_eq!(renamed_through(&root, &calls), Ok(true));
    assert_eq!(std::fs::read(&old).unwrap(), b"newer");
    let moved = std::fs::read(root.join("moved/kept.json")).unwrap();
    assert_eq!(moved, b"state");
}

#[test]
fn a_file_whose_old_name_cannot_be_taken_away_is_not_moved() {
    if rustix::process::geteuid().is_root() {
        return;
    }
    let (_dir, root, _elsewhere) = project("move-linked-refused");
    let config = root.join("config");
    let closed = |bits| {
        std::fs::set_permissions(&config, std::os::unix::fs::PermissionsExt::from_mode(bits))
            .unwrap();
    };
    closed(0o500);
    let calls = Calls {
        place: &unplaced,
        ..SYSTEM
    };
    let refused = renamed_through(&root, &calls);
    closed(0o700);
    assert_eq!(reason(refused), FilesErrorKind::Refused);
    assert_eq!(names(&root.join("moved")), Vec::<String>::new());
    assert_eq!(std::fs::read(config.join("kept.json")).unwrap(), b"state");
}

#[test]
fn a_move_whose_directories_cannot_be_flushed_is_named_as_moved() {
    for unflushed in ["moved", "config"] {
        let (_dir, root, _elsewhere) = project("move-unflushed");
        let at = root.join(unflushed);
        let fsync = |here: &OwnedFd| {
            if is(here, &at) {
                Err(Errno::IO)
            } else {
                Ok(())
            }
        };
        let refused = renamed_through(
            &root,
            &Calls {
                fsync: &fsync,
                ..SYSTEM
            },
        )
        .unwrap_err();
        assert_eq!(refused.reason(), FilesErrorKind::Unflushed, "{unflushed}");
        assert!(
            refused
                .detail()
                .starts_with("its directory was not flushed: "),
            "{refused}"
        );
        assert_eq!(
            std::fs::read(root.join("moved/kept.json")).unwrap(),
            b"state"
        );
    }
}

#[test]
fn a_move_that_found_the_name_taken_flushes_nothing() {
    let (_dir, root, _elsewhere) = project("move-taken-unflushed");
    std::fs::create_dir(root.join("moved")).unwrap();
    std::fs::write(root.join("moved/kept.json"), "theirs").unwrap();
    let flushed = Cell::new(0_u32);
    let fsync = |_: &_| {
        flushed.set(flushed.get() + 1);
        Ok(())
    };
    let moved = renamed_through(
        &root,
        &Calls {
            fsync: &fsync,
            ..SYSTEM
        },
    );
    assert_eq!(moved, Ok(false));
    assert_eq!(flushed.get(), 0);
}

/// What root was asked to give away: the number of each file, and to whom.
type Given = std::cell::RefCell<Vec<(u64, u32, u32)>>;

/// Calls as root makes them, which note in `given` what they give away.
fn as_root(
    given: &Given,
) -> impl Fn(&OwnedFd, rustix::fs::Uid, rustix::fs::Gid) -> rustix::io::Result<()> + '_ {
    |file, owner, group| {
        let number = std::fs::File::from(file.try_clone().unwrap())
            .metadata()
            .unwrap()
            .ino();
        given
            .borrow_mut()
            .push((number, owner.as_raw(), group.as_raw()));
        Ok(())
    }
}

#[test]
fn what_root_makes_goes_to_the_owner_of_the_directory_it_is_in() {
    let (_dir, root, _elsewhere) = project("inherit");
    let given = Given::default();
    let fchown = as_root(&given);
    let calls = Calls {
        writer: &|| rustix::fs::Uid::ROOT,
        fchown: &fchown,
        ..SYSTEM
    };
    let files = Directory::new(&root);
    let kept = Kept::OWNER.inheriting_owner(true);
    let at = below("made/claim");
    let made = created_new(&files, &at, b"ours", kept, &|| (), &calls);
    assert_eq!(made, Ok(true));
    let opened = opened_new(&files, &below("made/open"), kept, &|| (), &calls);
    assert!(opened.unwrap().is_some());
    let directory = super::made_directory(&files, &below("made/in"), kept, &|| (), &calls);
    assert_eq!(directory, Ok(true));

    let owner = std::fs::metadata(&root).unwrap();
    let to = |path: &str| {
        let made = std::fs::metadata(root.join(path)).unwrap();
        (made.ino(), owner.uid(), owner.gid())
    };
    let all = ["made", "made/claim", "made/open", "made/in"].map(to);
    assert_eq!(*given.borrow(), all);

    // Nobody else gives anything away, and root does where it is asked.
    given.borrow_mut().clear();
    let person = Calls {
        writer: &|| rustix::fs::Uid::from_raw(rustix::process::geteuid().as_raw().max(1)),
        fchown: &fchown,
        ..SYSTEM
    };
    let loose = kept.owning(false);
    for (name, kept, calls) in [
        ("made/person", loose, &person),
        ("made/root", Kept::PRIVATE, &calls),
    ] {
        let made = created_new(&files, &below(name), b"", kept, &|| (), calls);
        assert_eq!(made, Ok(true), "{name}");
    }
    assert!(given.borrow().is_empty());
}

#[test]
fn a_file_that_cannot_be_given_away_is_not_made() {
    let (_dir, root, _elsewhere) = project("inherit-refused");
    let calls = Calls {
        writer: &|| rustix::fs::Uid::ROOT,
        fchown: &|_, _, _| Err(Errno::PERM),
        ..SYSTEM
    };
    let files = Directory::new(&root);
    let kept = Kept::PRIVATE.inheriting_owner(true);
    let made = created_new(&files, &below("config/a"), b"", kept, &|| (), &calls);
    assert_eq!(reason(made), FilesErrorKind::Refused);
    let opened = opened_new(&files, &below("config/a"), kept, &|| (), &calls);
    assert_eq!(reason(opened), FilesErrorKind::Refused);
    assert_eq!(names(&root.join("config")), ["kept.json"]);
}

#[test]
fn root_trusts_the_owner_of_the_root_where_it_gives_to_them_and_only_then() {
    if rustix::process::geteuid().is_root() {
        // Nobody else owns a directory here to tell the two apart by.
        return;
    }
    let (_dir, root, _elsewhere) = project("inherit-owned");
    let calls = Calls {
        writer: &|| rustix::fs::Uid::ROOT,
        fchown: &|_, _, _| Ok(()),
        ..SYSTEM
    };
    let make = |files: &Directory, name: &str, kept| {
        created_new(files, &below(name), b"", kept, &|| (), &calls)
    };
    let files = Directory::new(&root);
    let giving = Kept::OWNER.inheriting_owner(true);
    assert_eq!(make(&files, "config/a", giving), Ok(true));
    // The directory is the person's, and what root keeps is its own.
    let kept = make(&files, "config/b", Kept::OWNER);
    assert_eq!(reason(kept), FilesErrorKind::NotOwned);
    let system = Directory::new("/");
    let usr = below("usr");
    let own = super::made_directory(&system, &usr, Kept::OWNER, &|| (), &calls);
    assert_eq!(own, Ok(false));
    // And one of neither is nobody's that is trusted: the root here is the
    // system's, and the directory below it the person's.
    let path = root.join("config/c");
    let from_the_top = path.to_str().unwrap().trim_start_matches('/');
    let theirs = make(&system, from_the_top, giving);
    assert_eq!(reason(theirs), FilesErrorKind::NotOwned);
}

#[test]
fn another_directory_put_where_root_made_one_is_not_given_away() {
    let (_dir, root, _elsewhere) = project("inherit-swapped");
    // What its owner had there takes the place of the one that was made.
    let make = |here: &OwnedFd, name: &OsStr, bits| {
        (SYSTEM.make)(here, name, bits)?;
        std::fs::write(root.join(name).join("theirs"), "theirs").unwrap();
        Ok(())
    };
    let calls = Calls {
        make: &make,
        writer: &|| rustix::fs::Uid::ROOT,
        fchown: &|_, _, _| panic!("nothing is given away"),
        ..SYSTEM
    };
    let files = Directory::new(&root);
    let kept = Kept::PRIVATE.inheriting_owner(true);
    let swapped = created_new(&files, &below("made/a"), b"", kept, &|| (), &calls);
    assert_eq!(reason(swapped), FilesErrorKind::Escaped);
    assert_eq!(names(&root.join("made")), ["theirs"]);
    // One that stood there is opened, and neither given away nor refused.
    let there = super::made_directory(&files, &below("config"), kept, &|| (), &calls);
    assert_eq!(there, Ok(false));
}

#[test]
fn modes_left_to_the_umask_are_those_the_system_makes() {
    use std::os::unix::fs::{DirBuilderExt as _, OpenOptionsExt as _};
    let (_dir, root, _elsewhere) = project("umask");
    std::fs::File::options()
        .write(true)
        .create_new(true)
        .mode(0o666)
        .open(root.join("file"))
        .unwrap();
    let mut builder = std::fs::DirBuilder::new();
    builder.mode(0o777).create(root.join("directory")).unwrap();
    let calls = Calls {
        fchmod: &|_, _| panic!("the system made the mode"),
        ..SYSTEM
    };
    let kept = Kept::SHARED
        .with_file_mode(0o666)
        .with_directory_mode(0o777)
        .narrowed_by_umask(true);
    let files = Directory::new(&root);
    let made = created_new(&files, &below("made/new"), b"", kept, &|| (), &calls);
    assert_eq!(made, Ok(true));
    assert_eq!(mode(&root.join("made")), mode(&root.join("directory")));
    assert_eq!(mode(&root.join("made/new")), mode(&root.join("file")));
}

#[test]
fn a_file_that_is_to_be_named_whole_is_refused_where_only_an_empty_one_takes_its_name() {
    let (_dir, root, _elsewhere) = project("named-whole");
    let files = Directory::new(&root);
    let kept = Kept::OWNER.named_whole(true);
    let create = |calls: &Calls<'_>| {
        created_new(&files, &below("config/claim"), b"ours", kept, &|| (), calls)
    };
    let refused = create(&BARE).unwrap_err();
    assert_eq!(refused.reason(), FilesErrorKind::Unsupported, "{refused}");
    assert!(refused.detail().contains("nor hard links"), "{refused}");
    assert_eq!(names(&root.join("config")), ["kept.json"]);
    // What is refused for another reason is said as that.
    let link = |_: &_, _: &OsStr, _: &_, _: &OsStr| Err(Errno::IO);
    let broken = Calls {
        link: &link,
        ..BARE
    };
    assert_eq!(reason(create(&broken)), FilesErrorKind::Refused);
    let linked = Calls {
        place: &unplaced,
        ..SYSTEM
    };
    assert_eq!(create(&linked), Ok(true));
    assert_eq!(create(&SYSTEM), Ok(false));
    assert_eq!(std::fs::read(root.join("config/claim")).unwrap(), b"ours");
}

/// Calls that count what is flushed, by the number of each directory.
type Flushes = std::cell::RefCell<Vec<u64>>;

fn counting(flushes: &Flushes) -> impl Fn(&OwnedFd) -> rustix::io::Result<()> + '_ {
    |here| {
        let number = fstat(here).unwrap().st_ino;
        flushes.borrow_mut().push(number);
        Ok(())
    }
}

#[test]
fn each_directory_made_on_the_way_is_flushed_in_its_own_and_one_that_was_there_is_not() {
    let (_dir, root, _elsewhere) = project("way-flushed");
    let flushes = Flushes::default();
    let fsync = counting(&flushes);
    let calls = Calls {
        fsync: &fsync,
        ..SYSTEM
    };
    let files = Directory::new(&root);
    let create = |path: &str| {
        let made = created_new(&files, &below(path), b"x", Kept::OWNER, &|| (), &calls);
        assert_eq!(made, Ok(true), "{path}");
        flushes.take()
    };
    let number = |path: &str| std::fs::metadata(root.join(path)).unwrap().ino();
    let (first, again) = (create("a/b/one"), create("a/b/two"));
    assert_eq!(first, ["", "a", "a/b"].map(number));
    assert_eq!(again, [number("a/b")]);

    let (from, to) = (below("a/b/one"), below("c/one"));
    let moved = renamed(&files, &from, &to, Kept::OWNER, &|| (), &calls);
    assert_eq!(moved, Ok(true));
    assert_eq!(flushes.take(), ["", "c", "a/b"].map(number));

    let make = |path: &str| {
        super::made_directory(&files, &below(path), Kept::OWNER, &|| (), &calls).unwrap()
    };
    assert!(make("d/e"));
    assert_eq!(flushes.take(), ["", "d", "d/e"].map(number));
    assert!(!make("d/e"));
    assert_eq!(flushes.take().len(), 0);
}

#[test]
fn a_directory_on_the_way_that_cannot_be_flushed_is_said_once_all_of_it_is_done() {
    let (_dir, root, _elsewhere) = project("way-unflushed");
    let fsync = |here: &OwnedFd| {
        if is(here, &root) {
            Err(Errno::IO)
        } else {
            Ok(())
        }
    };
    let calls = Calls {
        fsync: &fsync,
        ..SYSTEM
    };
    let files = Directory::new(&root);
    let made = created_new(&files, &below("a/new"), b"x", Kept::OWNER, &|| (), &calls);
    assert_eq!(reason(made), FilesErrorKind::Unflushed);
    assert_eq!(std::fs::read(root.join("a/new")).unwrap(), b"x");
    let to = below("b/moved");
    let moved = renamed(&files, &below("a/new"), &to, Kept::OWNER, &|| (), &calls);
    assert_eq!(reason(moved), FilesErrorKind::Unflushed);
    assert_eq!(names(&root.join("b")), ["moved"]);
    let directory = super::made_directory(&files, &below("c/d"), Kept::OWNER, &|| (), &calls);
    assert_eq!(reason(directory), FilesErrorKind::Unflushed);
    assert!(root.join("c/d").is_dir());
    // A handle is answered all the same, as it says nothing of its name.
    let opened = opened_new(&files, &below("e/f"), Kept::OWNER, &|| (), &calls);
    assert!(opened.unwrap().is_some());
}

#[test]
fn an_empty_file_is_moved_where_a_move_gives_it_another_number() {
    let (_dir, root, _elsewhere) = project("move-empty");
    let kept = root.join("config/kept.json");
    let renumbers = |holds: &'static str| {
        std::fs::write(&kept, holds).unwrap();
        let at = std::fs::metadata(&kept).unwrap().modified().unwrap();
        let (root, done) = (root.clone(), Cell::new(false));
        move |from: &OwnedFd, name: &OsStr, to: &OwnedFd, new: &OsStr| -> rustix::io::Result<()> {
            (SYSTEM.place)(from, name, to, new)?;
            if !done.replace(true) {
                // Another file of the same look, made while this one stands.
                let (moved, other) = (root.join("moved/kept.json"), root.join("other"));
                std::fs::write(&other, holds).unwrap();
                let mode = std::fs::metadata(&moved).unwrap().permissions();
                std::fs::set_permissions(&other, mode).unwrap();
                let held = std::fs::File::options().write(true).open(&other).unwrap();
                held.set_modified(at).unwrap();
                std::fs::rename(&other, &moved).unwrap();
            }
            Ok(())
        }
    };
    let place = renumbers("");
    let calls = Calls {
        place: &place,
        ..SYSTEM
    };
    assert_eq!(renamed_through(&root, &calls), Ok(true));
    assert!(!kept.exists());
    // One that holds anything is told by its number, and another is put back.
    std::fs::remove_dir_all(root.join("moved")).unwrap();
    let place = renumbers("state");
    let calls = Calls {
        place: &place,
        ..SYSTEM
    };
    assert_eq!(
        reason(renamed_through(&root, &calls)),
        FilesErrorKind::Escaped
    );
}
