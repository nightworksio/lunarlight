//! What is made aside goes to its place as a platform with no handle to reach
//! a directory by does it. Every test here runs on Windows and on Unix.

use std::cell::Cell;
use std::collections::BTreeMap;
use std::io::{Error, ErrorKind, Write as _};
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use lunarlight_files::{FilesErrorKind, Kept, Place};

use super::{Calls, Hidden, SYSTEM, newest, take_old};
use crate::Directory;
use crate::aside::{Misplaced, Plan, Restored};
use crate::tests::{below, link_directory, names, scratch};

fn plan(replaces: bool) -> Plan {
    Plan {
        replaces,
        makes: true,
        directories: BTreeMap::new(),
        #[cfg(unix)]
        names: BTreeMap::new(),
    }
}

/// A hidden directory in `to` below `files`, filled by the calls an archive is
/// unpacked by.
fn filled(files: &Directory) -> Hidden {
    let to = below("to");
    let hidden = Hidden::make(files, Place::Below(&to), Kept::SHARED);
    let hidden = hidden.unwrap().unwrap();
    assert_eq!(hidden.stood, 1);
    hidden.make_directory(&below("d"), Kept::SHARED).unwrap();
    for (path, holds) in [("a", "a"), ("d/in/x", "x"), ("d/y", "y"), ("z", "z")] {
        let at = below(path);
        let made = hidden.create(&at, Kept::SHARED).unwrap();
        made.unwrap().write_all(holds.as_bytes()).unwrap();
        assert!(hidden.create(&at, Kept::SHARED).unwrap().is_none());
    }
    hidden
}

fn through(files: &Directory, plan: &Plan, calls: &Calls<'_>) -> Result<(), Misplaced> {
    filled(files).put_through(plan, calls)
}

fn read(root: &Path, path: &str) -> String {
    std::fs::read_to_string(root.join(path)).unwrap()
}

/// What a file system without hard links answers.
fn unlinked(_: &Path, _: &Path) -> std::io::Result<()> {
    Err(Error::from(ErrorKind::PermissionDenied))
}

/// Both ways a name is given: a file's by a hard link, or by taking it first
/// with an empty file, and a directory's by taking it first with an empty
/// directory, which the rename goes over.
#[test]
fn what_is_aside_goes_to_its_place_both_ways_and_into_what_is_there() {
    let linkless = Calls {
        link: &unlinked,
        ..SYSTEM
    };
    for (at, calls) in [SYSTEM, linkless].into_iter().enumerate() {
        let dir = scratch(&format!("looked-aside-put-{at}"));
        let (root, files) = (dir.path(), Directory::new(dir.path()));
        std::fs::create_dir_all(root.join("to/d")).unwrap();
        std::fs::write(root.join("to/d/kept"), "kept").unwrap();
        assert_eq!(through(&files, &plan(false), &calls), Ok(()), "{at}");
        assert_eq!(names(root), ["to"], "{at}");
        assert_eq!(names(&root.join("to")), ["a", "d", "z"], "{at}");
        assert_eq!(names(&root.join("to/d")), ["in", "kept", "y"], "{at}");
        assert_eq!(read(root, "to/d/in/x"), "x");
    }
    // What is missing of the way is made in it, and goes with it in one step.
    let dir = scratch("looked-aside-put-way");
    let files = Directory::new(dir.path());
    let into = below("to/new");
    std::fs::create_dir(dir.path().join("to")).unwrap();
    let hidden = Hidden::make(&files, Place::Below(&into), Kept::SHARED);
    let hidden = hidden.unwrap().unwrap();
    assert_eq!(hidden.stood, 1);
    assert!(
        hidden
            .create(&below("new/a"), Kept::SHARED)
            .unwrap()
            .is_some()
    );
    hidden.touch("touched").unwrap();
    assert_eq!(hidden.put(&plan(false)), Ok(None));
    assert_eq!(names(&dir.path().join("to")), ["new"]);
    assert_eq!(names(&dir.path().join("to/new")), ["a"]);
    let unmade = Hidden::make(
        &files,
        Place::Below(&below("no")),
        Kept::SHARED.making(false),
    );
    assert_eq!(unmade.err().unwrap().reason(), FilesErrorKind::Absent);
}

#[test]
fn what_was_moved_goes_back_where_a_later_name_is_refused() {
    let dir = scratch("looked-aside-undone");
    let (root, files) = (dir.path(), Directory::new(dir.path()));
    std::fs::create_dir_all(root.join("to/d")).unwrap();
    let refused = Cell::new(false);
    let link = |from: &Path, to: &Path| {
        if from.ends_with("z") && !refused.replace(true) {
            // No other way is left either, as a directory took the name.
            std::fs::create_dir(to).unwrap();
        }
        (SYSTEM.link)(from, to)
    };
    let calls = Calls {
        link: &link,
        ..SYSTEM
    };
    let misplaced = through(&files, &plan(false), &calls).unwrap_err();
    assert_eq!((misplaced.at, misplaced.why), (vec!["z".to_owned()], None));
    assert_eq!(names(&root.join("to")), ["d", "z"]);
    assert_eq!(names(&root.join("to/d")), Vec::<String>::new());
}

#[test]
fn what_stands_in_the_way_is_seen_before_anything_is_moved() {
    let dir = scratch("looked-aside-checked");
    let (root, files) = (dir.path(), Directory::new(dir.path()));
    std::fs::create_dir_all(root.join("to/d")).unwrap();
    std::fs::write(root.join("to/d/y"), "theirs").unwrap();
    let taken = through(&files, &plan(false), &SYSTEM).unwrap_err();
    assert_eq!((taken.at.len(), taken.why), (2, None));
    std::fs::create_dir(root.join("to/z")).unwrap();
    let refused = through(&files, &plan(true), &SYSTEM).unwrap_err();
    assert_eq!(refused.at, ["z"]);
    assert_eq!(refused.why.unwrap().0, FilesErrorKind::Refused);
    assert_eq!(read(root, "to/d/y"), "theirs");
    assert_eq!(names(&root.join("to")), ["d", "z"]);
    std::fs::remove_dir(root.join("to/z")).unwrap();
    assert_eq!(through(&files, &plan(true), &SYSTEM), Ok(()));
    assert_eq!(read(root, "to/d/y"), "y");

    // A file, or a link, where a directory is to go.
    std::fs::remove_dir_all(root.join("to")).unwrap();
    std::fs::create_dir(root.join("to")).unwrap();
    std::fs::write(root.join("to/d"), "d").unwrap();
    let file = through(&files, &plan(true), &SYSTEM).unwrap_err();
    std::fs::remove_file(root.join("to/d")).unwrap();
    std::fs::create_dir(root.join("elsewhere")).unwrap();
    link_directory(&root.join("elsewhere"), &root.join("to/d"));
    let link = through(&files, &plan(true), &SYSTEM).unwrap_err();
    for refused in [file, link] {
        assert_eq!(refused.at, ["d"]);
        assert_eq!(refused.why.unwrap().0, FilesErrorKind::Escaped);
    }
    assert_eq!(names(&root.join("elsewhere")), Vec::<String>::new());
}

#[test]
fn a_directory_is_given_its_time_and_a_tree_is_as_new_as_the_newest_in_it() {
    let dir = scratch("looked-aside-times");
    let (root, files) = (dir.path(), Directory::new(dir.path()));
    std::fs::create_dir(root.join("to")).unwrap();
    let at = UNIX_EPOCH.checked_add(Duration::from_secs(1_000_000_000));
    let restored = Restored {
        #[cfg(unix)]
        mode: None,
        #[cfg(unix)]
        owner: None,
        modified: at,
    };
    let timed = Plan {
        directories: BTreeMap::from([b"d".to_vec(), b"d/in".to_vec()].map(|it| (it, restored))),
        ..plan(false)
    };
    assert_eq!(through(&files, &timed, &SYSTEM), Ok(()));
    for path in ["to/d", "to/d/in"] {
        let looked = std::fs::metadata(root.join(path)).unwrap();
        assert_eq!(looked.modified().ok(), at, "{path}");
    }
    // The file in it is new, and so is the tree.
    assert!(newest(&root.join("to/d")).ok() > at);
}

#[test]
fn a_tree_is_taken_away_with_all_it_holds_once_it_is_old_and_nothing_it_points_at() {
    let dir = scratch("looked-aside-taken");
    let (root, files) = (dir.path(), Directory::new(dir.path()));
    std::fs::create_dir(root.join("to")).unwrap();
    std::fs::create_dir(root.join("elsewhere")).unwrap();
    std::fs::write(root.join("elsewhere/kept"), "kept").unwrap();
    let hidden = filled(&files);
    hidden.remove(&below("a")).unwrap();
    let at = root.join("to").join(hidden.at.name());
    assert_eq!(names(&at), ["d", "z"]);
    link_directory(&root.join("elsewhere"), &at.join("link"));
    let (before, later) = (UNIX_EPOCH, SystemTime::now() + Duration::from_hours(1));
    assert_eq!(take_old(&files, &hidden.at, before), Ok(false));
    assert_eq!(take_old(&files, &hidden.at, later), Ok(true));
    assert_eq!(take_old(&files, &hidden.at, later), Ok(false));
    assert_eq!(take_old(&files, &below("absent/in"), later), Ok(false));
    filled(&files).take_away();
    assert_eq!(names(&root.join("to")), Vec::<String>::new());
    assert_eq!(read(root, "elsewhere/kept"), "kept");
}
