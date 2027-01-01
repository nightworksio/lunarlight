//! A file or a directory moved to a name nothing stands at.

use super::*;
use crate::below_itself;
use crate::unix::tests::pipe;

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
