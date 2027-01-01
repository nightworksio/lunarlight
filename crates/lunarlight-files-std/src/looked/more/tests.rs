//! The rest of the port as a platform with no flag that refuses a link
//! does it, held on Unix as well.
//!
//! Every test here runs on Windows and on Unix, but those marked for
//! one of the two alone.

use std::cell::Cell;
use std::io::{Error, ErrorKind, Write as _};
use std::path::Path;
use std::time::{Duration, UNIX_EPOCH};

use lunarlight_files::{EntryKind, FilesError, FilesErrorKind, Kept, Place};

use super::{
    create, create_open, created_new, exists, list, made, make_directory, modified, opened_new,
    rename, renamed, seen, taken, told,
};
use crate::Directory;
use crate::looked::{Calls, SYSTEM, overwrite};
use crate::tests::{below, claimed, link_directory, link_file, names, project, shown, untouched};

fn reason<T: std::fmt::Debug>(answered: Result<T, FilesError>) -> FilesErrorKind {
    answered.unwrap_err().reason()
}

/// What the platform answers where it refuses a call.
fn denied<T>() -> std::io::Result<T> {
    Err(Error::from(ErrorKind::PermissionDenied))
}

#[test]
fn a_file_is_made_only_where_none_is_and_what_is_there_is_left() {
    let (_dir, root, elsewhere) = project("looked-create");
    link_file(&elsewhere.join("kept.json"), &root.join("pointer"));
    let files = Directory::new(&root);
    let at = below("made/deep/claim");

    assert_eq!(create(&files, &at, b"first", Kept::OWNER, &|| ()), Ok(true));
    assert_eq!(
        create(&files, &at, b"second", Kept::OWNER, &|| ()),
        Ok(false)
    );

    assert_eq!(
        std::fs::read(root.join("made/deep/claim")).unwrap(),
        b"first"
    );
    assert_eq!(names(&root.join("made/deep")), ["claim"], "no hidden file");
    for taken in ["pointer", "config", "config/kept.json"] {
        assert_eq!(
            create(&files, &below(taken), b"ours", Kept::OWNER, &|| ()),
            Ok(false),
            "{taken}"
        );
    }
    assert!(untouched(&elsewhere));
    assert_eq!(names(&root), ["config", "made", "pointer"]);
    assert_eq!(names(&root.join("config")), ["kept.json"]);
}

#[test]
fn a_file_made_new_goes_through_no_link_and_makes_no_directory_it_is_not_to() {
    let (_dir, root, elsewhere) = project("looked-create-refused");
    link_directory(&elsewhere, &root.join("linked"));
    let files = Directory::new(&root);
    let through = create(&files, &below("linked/claim"), b"x", Kept::SHARED, &|| ());
    assert_eq!(reason(through), FilesErrorKind::Escaped);
    let unmaking = Kept::SHARED.making(false);
    let unmade = create(&files, &below("missing/claim"), b"x", unmaking, &|| ());
    assert_eq!(reason(unmade), FilesErrorKind::Absent);
    assert!(untouched(&elsewhere));
    assert!(!root.join("missing").exists());
}

#[test]
fn a_file_is_made_new_through_no_link_that_points_at_nothing() {
    let (_dir, root, elsewhere) = project("looked-create-dangling");
    link_file(&elsewhere.join("made"), &root.join("pointer"));
    let files = Directory::new(&root);
    let at = below("pointer");

    // The link is what stands at the name: it is taken, and nothing is
    // made where the link points.
    assert_eq!(create(&files, &at, b"ours", Kept::OWNER, &|| ()), Ok(false));
    let opened = create_open(&files, &at, Kept::OWNER, &|| ());
    assert!(opened.unwrap().is_none());

    assert!(untouched(&elsewhere));
    assert_eq!(names(&root), ["config", "pointer"]);
}

/// A file made new at `config/claim` below `root`, through `calls`.
fn created_through(root: &Path, calls: &Calls<'_>) -> Result<bool, FilesError> {
    claimed(root, calls, created_new)
}

/// What a file system without hard links answers.
fn unlinked(_: &Path, _: &Path) -> std::io::Result<()> {
    denied()
}

/// A file system that has none.
const BARE: Calls<'static> = Calls {
    link: &unlinked,
    ..SYSTEM
};

#[test]
fn a_file_is_made_new_where_there_is_no_link_and_what_is_there_is_left() {
    let (_dir, root, _elsewhere) = project("looked-create-linkless");
    assert_eq!(created_through(&root, &BARE), Ok(true));
    let claim = root.join("config/claim");
    assert_eq!(std::fs::read(&claim).unwrap(), b"ours");
    assert_eq!(names(&root.join("config")), ["claim", "kept.json"]);
    std::fs::write(&claim, "theirs").unwrap();
    assert_eq!(created_through(&root, &BARE), Ok(false));
    assert_eq!(std::fs::read(&claim).unwrap(), b"theirs");
    std::fs::remove_file(&claim).unwrap();
    std::fs::create_dir(&claim).unwrap();
    assert_eq!(created_through(&root, &BARE), Ok(false));
    assert_eq!(names(&root.join("config")), ["claim", "kept.json"]);

    let create = |_: &Path| denied();
    let refused = created_through(
        &root,
        &Calls {
            create: &create,
            ..SYSTEM
        },
    );
    assert_eq!(reason(refused), FilesErrorKind::Refused);
}

/// Windows says so of a directory, where others say that the name is taken.
#[test]
fn a_name_that_is_denied_where_something_stands_is_taken() {
    let (_dir, root, _elsewhere) = project("looked-create-denied");
    std::fs::create_dir(root.join("config/claim")).unwrap();
    let create = |at: &Path| {
        if at.ends_with("claim") {
            denied()
        } else {
            (SYSTEM.create)(at)
        }
    };
    let calls = Calls {
        create: &create,
        ..BARE
    };
    assert_eq!(created_through(&root, &calls), Ok(false));
    assert_eq!(names(&root.join("config")), ["claim", "kept.json"]);
}

#[test]
fn a_name_that_cannot_be_taken_or_moved_over_is_refused_and_leaves_nothing() {
    let (_dir, root, _elsewhere) = project("looked-create-refused-late");
    // The hidden file is made, and its name is not.
    let create = |at: &Path| {
        if at.ends_with("claim") {
            denied()
        } else {
            (SYSTEM.create)(at)
        }
    };
    let untaken = Calls {
        create: &create,
        ..BARE
    };
    assert_eq!(
        reason(created_through(&root, &untaken)),
        FilesErrorKind::Refused
    );
    assert_eq!(names(&root.join("config")), ["kept.json"]);

    let rename = |_: &Path, _: &Path| denied();
    let unmoved = Calls {
        rename: &rename,
        ..BARE
    };
    assert_eq!(
        reason(created_through(&root, &unmoved)),
        FilesErrorKind::Refused
    );
    assert_eq!(names(&root.join("config")), ["kept.json"]);

    // What is written there meanwhile is theirs, and left.
    let claim = root.join("config/claim");
    let rename = |_: &Path, _: &Path| {
        std::fs::write(&claim, "theirs").unwrap();
        denied()
    };
    let raced = Calls {
        rename: &rename,
        ..BARE
    };
    assert_eq!(
        reason(created_through(&root, &raced)),
        FilesErrorKind::Refused
    );
    assert_eq!(std::fs::read(&claim).unwrap(), b"theirs");
    std::fs::remove_file(&claim).unwrap();
    let create = |at: &Path| {
        let made = (SYSTEM.create)(at)?;
        if at.ends_with("claim") {
            std::fs::write(at, "theirs").unwrap();
        }
        Ok(made)
    };
    let written = Calls {
        create: &create,
        ..BARE
    };
    assert_eq!(created_through(&root, &written), Ok(false));
    assert_eq!(std::fs::read(&claim).unwrap(), b"theirs");
}

#[test]
fn each_answer_of_the_step_is_read_as_taken_or_refused() {
    let path = below("config/claim");
    assert_eq!(taken(&path, Ok(7)), Ok(Some(7)));
    for kind in [ErrorKind::AlreadyExists, ErrorKind::DirectoryNotEmpty] {
        assert_eq!(taken::<()>(&path, Err(Error::from(kind))), Ok(None));
    }
    assert_eq!(
        reason(taken::<()>(&path, denied())),
        FilesErrorKind::Refused
    );
}

#[test]
fn a_handle_is_handed_back_for_a_file_made_new_and_none_where_one_is() {
    let (_dir, root, elsewhere) = project("looked-open");
    link_file(&elsewhere.join("kept.json"), &root.join("pointer"));
    let files = Directory::new(&root);
    let at = below("streamed/big.tar");

    let mut handle = create_open(&files, &at, Kept::OWNER, &|| ())
        .unwrap()
        .unwrap();
    handle.write_all(b"part one, part two").unwrap();
    drop(handle);

    assert_eq!(
        std::fs::read(root.join("streamed/big.tar")).unwrap(),
        b"part one, part two"
    );
    for taken in ["streamed/big.tar", "pointer", "config"] {
        let opened = create_open(&files, &below(taken), Kept::OWNER, &|| ());
        assert!(opened.unwrap().is_none(), "{taken}");
    }
    assert!(untouched(&elsewhere));

    let create = |_: &Path| denied();
    let refused = opened_new(
        &files,
        &below("config/new"),
        Kept::OWNER,
        &|| (),
        &Calls {
            create: &create,
            ..SYSTEM
        },
    );
    assert_eq!(reason(refused), FilesErrorKind::Refused);
    // The same refusal at a name something stands at says the name is
    // taken, as Windows refuses a file made at the name of a directory.
    let standing = opened_new(
        &files,
        &below("config"),
        Kept::OWNER,
        &|| (),
        &Calls {
            create: &create,
            ..SYSTEM
        },
    );
    assert!(standing.unwrap().is_none());
    // A name the platform says is taken is taken, though what stood at it
    // is gone by the time it is looked at.
    let taken = |_: &Path| Err(Error::from(ErrorKind::AlreadyExists));
    let gone = opened_new(
        &files,
        &below("config/new"),
        Kept::OWNER,
        &|| (),
        &Calls {
            create: &taken,
            ..SYSTEM
        },
    );
    assert!(gone.unwrap().is_none());
    let unmade = create_open(
        &files,
        &below("missing/new"),
        Kept::OWNER.making(false),
        &|| (),
    );
    assert_eq!(reason(unmade), FilesErrorKind::Absent);
}

#[test]
fn a_file_or_a_directory_is_moved_and_never_over_anything() {
    for calls in [SYSTEM, BARE] {
        let (_dir, root, elsewhere) = project("looked-move");
        let files = Directory::new(&root);
        let moves = |from: &str, to: &str| {
            let (from, to) = (below(from), below(to));
            renamed(&files, &from, &to, Kept::OWNER, &|| (), &calls)
        };
        assert_eq!(moves("config/kept.json", "made/b"), Ok(true));
        assert_eq!(names(&root.join("config")), Vec::<String>::new());
        assert_eq!(std::fs::read(root.join("made/b")).unwrap(), b"state");
        assert_eq!(moves("made", "settings"), Ok(true));
        assert_eq!(names(&root), ["config", "settings"]);
        assert_eq!(std::fs::read(root.join("settings/b")).unwrap(), b"state");

        std::fs::write(root.join("other"), "other").unwrap();
        for (from, to) in [
            ("settings/b", "other"),
            ("settings/b", "config"),
            ("settings/b", "settings/b"),
            ("settings", "other"),
            ("settings", "config"),
        ] {
            assert_eq!(moves(from, to), Ok(false), "{from} to {to}");
        }
        assert_eq!(names(&root), ["config", "other", "settings"]);
        assert_eq!(std::fs::read(root.join("other")).unwrap(), b"other");
        assert_eq!(std::fs::read(root.join("settings/b")).unwrap(), b"state");

        link_file(&elsewhere.join("kept.json"), &root.join("pointer"));
        link_directory(&elsewhere, &root.join("linked"));
        for (from, to, why) in [
            ("absent", "moved", FilesErrorKind::Absent),
            ("nowhere/absent", "moved", FilesErrorKind::Absent),
            ("pointer", "moved", FilesErrorKind::Escaped),
            ("linked", "moved", FilesErrorKind::Escaped),
            ("linked/kept.json", "moved", FilesErrorKind::Escaped),
            ("settings/b", "linked/b", FilesErrorKind::Escaped),
            ("settings", "settings/in/it", FilesErrorKind::Refused),
        ] {
            assert_eq!(reason(moves(from, to)), why, "{from} to {to}");
        }
        assert!(untouched(&elsewhere));
        assert!(!root.join("moved").exists());
        assert_eq!(names(&root.join("settings")), ["b"]);
    }
}

#[test]
fn a_directory_that_got_something_while_its_name_was_taken_is_left() {
    let (_dir, root, _elsewhere) = project("looked-move-filled");
    let to = root.join("settings");
    let make = |at: &Path| {
        (SYSTEM.make)(at)?;
        std::fs::write(at.join("theirs"), "theirs")
    };
    let filled = Calls {
        make: &make,
        ..SYSTEM
    };
    let (from, new) = (below("config"), below("settings"));
    let files = Directory::new(&root);
    let moved = renamed(&files, &from, &new, Kept::OWNER, &|| (), &filled);
    assert_eq!(moved, Ok(false));
    assert_eq!(names(&to), ["theirs"]);
    assert_eq!(names(&root.join("config")), ["kept.json"]);

    let rename = |_: &Path, _: &Path| denied();
    let unmoved = Calls {
        rename: &rename,
        ..SYSTEM
    };
    let other = below("other");
    let moved = renamed(&files, &from, &other, Kept::OWNER, &|| (), &unmoved);
    assert_eq!(reason(moved), FilesErrorKind::Refused);
    assert!(!root.join("other").exists());
}

#[test]
fn a_file_whose_old_name_cannot_be_taken_away_is_not_left_at_the_new_one() {
    let (_dir, root, _elsewhere) = project("looked-move-gone");
    let old = root.join("config/kept.json");
    // A directory put at the old name by then, which no file's removal
    // takes away.
    let link = |from: &Path, to: &Path| {
        std::fs::hard_link(from, to)?;
        std::fs::remove_file(&old)?;
        std::fs::create_dir(&old)
    };
    let calls = Calls {
        link: &link,
        ..SYSTEM
    };
    let (from, to) = (below("config/kept.json"), below("moved"));
    let files = Directory::new(&root);
    let moved = renamed(&files, &from, &to, Kept::OWNER, &|| (), &calls);
    assert_eq!(reason(moved), FilesErrorKind::Refused);
    assert!(!root.join("moved").exists());
}

#[test]
fn a_file_is_written_over_where_it_stands_and_through_no_link() {
    let (_dir, root, elsewhere) = project("looked-overwrite");
    let files = Directory::new(&root);
    let at = below("config/kept.json");
    for contents in [&b"a longer state"[..], b"short"] {
        assert_eq!(overwrite(&files, &at, contents, &|| ()), Ok(true));
        assert_eq!(
            std::fs::read(root.join("config/kept.json")).unwrap(),
            contents
        );
    }
    link_file(&elsewhere.join("kept.json"), &root.join("pointer"));
    for (name, why) in [
        ("pointer", FilesErrorKind::Escaped),
        ("config", FilesErrorKind::Escaped),
    ] {
        let refused = overwrite(&files, &below(name), b"x", &|| ());
        assert_eq!(reason(refused), why, "{name}");
    }
    assert_eq!(overwrite(&files, &below("absent"), b"x", &|| ()), Ok(false));
    assert!(untouched(&elsewhere) && !root.join("absent").exists());
}

#[test]
fn a_directory_is_made_once_and_never_where_a_file_or_a_link_stands() {
    let (_dir, root, elsewhere) = project("looked-mkdir");
    link_directory(&elsewhere, &root.join("linked"));
    let files = Directory::new(&root);

    assert_eq!(
        make_directory(&files, &below("a/b"), Kept::OWNER, &|| ()),
        Ok(true)
    );
    assert_eq!(
        make_directory(&files, &below("a/b"), Kept::OWNER, &|| ()),
        Ok(false)
    );
    assert!(root.join("a/b").is_dir());
    let unmaking = Kept::OWNER.making(false);
    assert_eq!(
        reason(make_directory(
            &files,
            &below("missing/made"),
            unmaking,
            &|| ()
        )),
        FilesErrorKind::Absent
    );
    assert_eq!(
        make_directory(&files, &below("a/made"), unmaking, &|| ()),
        Ok(true)
    );
    for at in ["config/kept.json", "linked", "linked/below"] {
        let refused = make_directory(&files, &below(at), Kept::SHARED, &|| ());
        assert_eq!(reason(refused), FilesErrorKind::Escaped, "{at}");
    }
    assert!(untouched(&elsewhere));
}

#[test]
fn a_directory_put_at_the_name_as_it_is_made_or_refused_by_the_platform_is_said() {
    let (_dir, root, _elsewhere) = project("looked-mkdir-raced");
    let files = Directory::new(&root);
    let at = below("config/made");
    let raced = |_: &Path| Err(Error::from(ErrorKind::AlreadyExists));
    let refused = made(
        &files,
        &at,
        Kept::OWNER,
        &|| (),
        &Calls {
            make: &raced,
            ..SYSTEM
        },
    )
    .unwrap_err();
    assert_eq!(refused.reason(), FilesErrorKind::Escaped);
    assert_eq!(
        refused.detail(),
        "something was put at its name as it was made"
    );

    let make = |_: &Path| denied();
    let refused = made(
        &files,
        &at,
        Kept::OWNER,
        &|| (),
        &Calls {
            make: &make,
            ..SYSTEM
        },
    );
    assert_eq!(reason(refused), FilesErrorKind::Refused);

    let look = |at: &Path| {
        if at.ends_with("made") {
            denied()
        } else {
            (SYSTEM.look)(at)
        }
    };
    let refused = made(
        &files,
        &at,
        Kept::OWNER,
        &|| (),
        &Calls {
            look: &look,
            ..SYSTEM
        },
    );
    assert_eq!(reason(refused), FilesErrorKind::Refused);
    let unseen = seen(
        &files,
        &at,
        &|| (),
        &Calls {
            look: &look,
            ..SYSTEM
        },
    );
    assert_eq!(reason(unseen), FilesErrorKind::Refused);
}

#[test]
fn a_file_and_a_directory_stand_at_their_names_and_a_link_is_refused() {
    let (_dir, root, elsewhere) = project("looked-exists");
    link_file(&elsewhere.join("kept.json"), &root.join("pointer"));
    link_directory(&elsewhere, &root.join("linked"));
    let files = Directory::new(&root);
    assert_eq!(exists(&files, &below("config/kept.json"), &|| ()), Ok(true));
    assert_eq!(exists(&files, &below("config"), &|| ()), Ok(true));
    assert_eq!(exists(&files, &below("config/absent"), &|| ()), Ok(false));
    assert_eq!(exists(&files, &below("nowhere/absent"), &|| ()), Ok(false));
    for at in ["pointer", "linked", "linked/kept.json"] {
        assert_eq!(
            reason(exists(&files, &below(at), &|| ())),
            FilesErrorKind::Escaped,
            "{at}"
        );
        assert_eq!(
            reason(modified(&files, &below(at), &|| ())),
            FilesErrorKind::Escaped,
            "{at}"
        );
    }
    assert!(untouched(&elsewhere));
}

#[test]
fn a_time_is_told_as_the_platform_keeps_it_and_refused_where_it_tells_none() {
    let (_dir, root, _elsewhere) = project("looked-modified");
    let files = Directory::new(&root);
    let kept = below("config/kept.json");
    let time = UNIX_EPOCH + Duration::new(1_800_000_000, 500_000_000);
    std::fs::File::options()
        .write(true)
        .open(root.join("config/kept.json"))
        .unwrap()
        .set_modified(time)
        .unwrap();
    assert_eq!(modified(&files, &kept, &|| ()), Ok(Some(time)));
    assert!(
        modified(&files, &below("config"), &|| ())
            .unwrap()
            .is_some()
    );
    assert_eq!(modified(&files, &below("config/absent"), &|| ()), Ok(None));

    assert_eq!(told(&kept, Ok(time)), Ok(time));
    let untold = told(&kept, Err(Error::from(ErrorKind::Unsupported))).unwrap_err();
    assert_eq!(untold.reason(), FilesErrorKind::Unsupported);
    assert_eq!(untold.path(), "config/kept.json");
    assert!(
        untold
            .detail()
            .starts_with("the platform tells no time a file was changed: "),
        "{untold}"
    );
}

// A name on Unix is any bytes, and one that is no text is written from
// them. A name on Windows is UTF-16, which nothing here writes one from.
#[cfg(unix)]
#[test]
fn a_name_that_is_no_text_refuses_the_listing_here_too() {
    use std::os::unix::ffi::OsStrExt as _;

    let dir = crate::tests::scratch("looked-list-no-text");
    let unnamed = dir.path().join(std::ffi::OsStr::from_bytes(b"caf\xe9"));
    // A file system that takes only text has no such name to list.
    if std::fs::write(unnamed, "x").is_err() {
        return;
    }
    let files = Directory::new(dir.path());
    let refused = list(&files, Place::Root, 8, &|| ()).unwrap_err();
    assert_eq!(refused.reason(), FilesErrorKind::Refused);
    assert_eq!(refused.detail(), "a name in it is no text");
    crate::tests::other_names_are_listed(dir.path(), |files, most| {
        list(files, Place::Root, most, &|| ())
    });
}

#[test]
fn a_directory_is_listed_by_name_within_its_bound_and_nothing_followed() {
    let (_dir, root, elsewhere) = project("looked-list");
    for name in ["c.txt", "a.txt", "b.txt"] {
        std::fs::write(root.join(name), name).unwrap();
    }
    link_directory(&elsewhere, &root.join("linked"));
    let files = Directory::new(&root);

    let listed = list(&files, Place::Root, 5, &|| ()).unwrap().unwrap();
    assert_eq!(
        shown(&listed),
        [
            ("a.txt", EntryKind::File),
            ("b.txt", EntryKind::File),
            ("c.txt", EntryKind::File),
            ("config", EntryKind::Directory),
            ("linked", EntryKind::Other),
        ]
    );
    assert_eq!(
        list(&files, Place::Root, 6, &|| ()).unwrap().unwrap().len(),
        5
    );
    let over = list(&files, Place::Root, 4, &|| ()).unwrap_err();
    assert_eq!(over, FilesError::too_many(Place::Root, 4));

    let config = below("config");
    let inside = list(&files, Place::Below(&config), 1, &|| ())
        .unwrap()
        .unwrap();
    assert_eq!(shown(&inside), [("kept.json", EntryKind::File)]);
    for (at, why) in [
        ("config/absent", None),
        ("config/kept.json", Some(FilesErrorKind::Escaped)),
        ("linked", Some(FilesErrorKind::Escaped)),
    ] {
        let at = below(at);
        let listed = list(&files, Place::Below(&at), 8, &|| ());
        match why {
            None => assert_eq!(listed, Ok(None), "{at}"),
            Some(why) => assert_eq!(reason(listed), why, "{at}"),
        }
    }
    let rootless = Directory::new(root.join("absent"));
    assert_eq!(list(&rootless, Place::Root, 8, &|| ()), Ok(None));
    assert!(untouched(&elsewhere));
}

#[test]
fn each_call_runs_what_is_to_happen_meanwhile() {
    let (_dir, root, _elsewhere) = project("looked-more-meanwhile");
    let files = Directory::new(&root);
    let ran = Cell::new(0);
    let meanwhile = || ran.set(ran.get() + 1);
    create(&files, &below("claim"), b"a", Kept::SHARED, &meanwhile).unwrap();
    create_open(&files, &below("opened"), Kept::SHARED, &meanwhile).unwrap();
    make_directory(&files, &below("made"), Kept::SHARED, &meanwhile).unwrap();
    exists(&files, &below("claim"), &meanwhile).unwrap();
    modified(&files, &below("claim"), &meanwhile).unwrap();
    list(&files, Place::Root, 8, &meanwhile).unwrap();
    rename(
        &files,
        &below("claim"),
        &below("moved"),
        Kept::SHARED,
        &meanwhile,
    )
    .unwrap();
    overwrite(&files, &below("moved"), b"b", &meanwhile).unwrap();
    assert_eq!(ran.get(), 8);
}

// On Unix each of these is one name, and a file's: Windows alone reads
// them as a drive, a stream, a device or another name.
#[cfg(windows)]
#[test]
fn what_windows_reads_as_more_than_a_name_is_neither_made_nor_looked_at() {
    let (dir, _root, _elsewhere) = project("looked-more-windows-names");
    // A root as a program names one, so Windows reads each name as it
    // reads any.
    let root = crate::tests::spoken(&dir.path().join("root"));
    let files = Directory::new(&root);
    // A drive that stands first once its `.` is passed over is no path a
    // call takes, on any platform: it is refused as it is read, and the
    // same drive below a directory is the adapter's to refuse.
    let first = lunarlight_files::Below::new("./C:kept.json").unwrap_err();
    assert!(matches!(first, lunarlight_files::Error::Leaves(_)));
    assert_eq!(first.kind(), "absolute");
    for path in [
        "config/C:/kept.json",
        "config/C:kept.json",
        "config/kept.json:hidden",
        "config/kept.json::$DATA",
        "config::$INDEX_ALLOCATION/kept.json",
        "config/NUL",
        "config/con.txt",
        "COM1",
        "config/kept.json.",
        "config/kept.json ",
        "config./kept.json",
    ] {
        let at = below(path);
        let made = create(&files, &at, b"x", Kept::SHARED, &|| ());
        assert_eq!(reason(made), FilesErrorKind::Escaped, "{path}");
        let opened = create_open(&files, &at, Kept::SHARED, &|| ());
        assert_eq!(reason(opened), FilesErrorKind::Escaped, "{path}");
        let directory = make_directory(&files, &at, Kept::SHARED, &|| ());
        assert_eq!(reason(directory), FilesErrorKind::Escaped, "{path}");
        assert_eq!(
            reason(exists(&files, &at, &|| ())),
            FilesErrorKind::Escaped,
            "{path}"
        );
        assert_eq!(
            reason(modified(&files, &at, &|| ())),
            FilesErrorKind::Escaped,
            "{path}"
        );
        let listed = list(&files, Place::Below(&at), 8, &|| ());
        assert_eq!(reason(listed), FilesErrorKind::Escaped, "{path}");
    }
    assert_eq!(names(&root), ["config"]);
    assert_eq!(names(&root.join("config")), ["kept.json"]);
    assert_eq!(
        std::fs::read(root.join("config/kept.json")).unwrap(),
        b"state"
    );
}

#[test]
fn a_file_that_is_to_be_named_whole_is_refused_where_only_an_empty_one_takes_its_name() {
    let (_dir, root, _elsewhere) = project("looked-named-whole");
    let files = Directory::new(&root);
    let kept = Kept::OWNER.named_whole(true);
    let create = |calls: &Calls<'_>| {
        created_new(&files, &below("config/claim"), b"ours", kept, &|| (), calls)
    };
    let refused = create(&BARE).unwrap_err();
    assert_eq!(refused.reason(), FilesErrorKind::Unsupported, "{refused}");
    assert!(refused.detail().contains("nor hard links"), "{refused}");
    assert_eq!(names(&root.join("config")), ["kept.json"]);
    let link = |_: &Path, _: &Path| Err(ErrorKind::StorageFull.into());
    let full = Calls {
        link: &link,
        ..SYSTEM
    };
    assert_eq!(reason(create(&full)), FilesErrorKind::Refused);
    assert_eq!(create(&SYSTEM), Ok(true));
    assert_eq!(create(&SYSTEM), Ok(false));
    assert_eq!(std::fs::read(root.join("config/claim")).unwrap(), b"ours");
}
