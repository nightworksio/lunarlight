use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::path::Path;

use lunarlight_files::{FilesErrorKind, Kept, Place};
use rustix::fd::OwnedFd;
use rustix::fs::{Gid, Uid, fstat};
use rustix::io::Errno;

use super::{Calls, SYSTEM, hand, lies_in, put_through};
use crate::Directory;
use crate::aside::{Misplaced, Plan, Restored};
use crate::tests::{below, names, scratch};
use crate::unix::tests::mode;

/// A plan that writes over nothing and gives nothing.
fn plan() -> Plan {
    Plan {
        replaces: false,
        kept: Kept::SHARED,
        directories: BTreeMap::new(),
        names: BTreeMap::new(),
    }
}

/// What the directory `aside` below `root` is filled with.
fn fill(root: &Path) {
    for (path, holds) in [("a", "a"), ("d/in/x", "x"), ("d/y", "y"), ("z", "z")] {
        let at = root.join("aside").join(path);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(at, holds).unwrap();
    }
}

/// Puts what is aside below `root` into its directory `to`, through `calls`.
fn through(root: &Path, plan: &Plan, calls: &Calls<'_>) -> Result<Option<String>, Misplaced> {
    let to = below("to");
    let files = Directory::new(root);
    put_through(&files, &below("aside"), Place::Below(&to), plan, calls)
}

fn read(root: &Path, path: &str) -> String {
    std::fs::read_to_string(root.join(path)).unwrap()
}

fn without(_: &OwnedFd, _: &OsStr, _: &OwnedFd, _: &OsStr) -> rustix::io::Result<()> {
    Err(Errno::NOSYS)
}

const UNPLACED: Calls<'static> = Calls {
    place: &without,
    ..SYSTEM
};

const BARE: Calls<'static> = Calls {
    link: &without,
    ..UNPLACED
};

#[test]
fn what_is_aside_goes_to_its_place_on_every_file_system_and_into_what_is_there() {
    for (at, calls) in [SYSTEM, UNPLACED, BARE].into_iter().enumerate() {
        let dir = scratch(&format!("aside-put-{at}"));
        let root = dir.path();
        fill(root);
        std::fs::create_dir_all(root.join("to/d")).unwrap();
        std::fs::write(root.join("to/d/kept"), "kept").unwrap();
        assert_eq!(through(root, &plan(), &calls), Ok(None), "{at}");
        assert_eq!(names(root), ["to"], "{at}");
        assert_eq!(names(&root.join("to")), ["a", "d", "z"], "{at}");
        assert_eq!(names(&root.join("to/d")), ["in", "kept", "y"], "{at}");
        assert_eq!(read(root, "to/d/in/x"), "x");
    }
}

#[test]
fn each_directory_is_flushed_once_aside_and_once_more_where_something_went_into_it() {
    let dir = scratch("aside-flushed");
    let root = dir.path();
    fill(root);
    std::fs::create_dir_all(root.join("to/d")).unwrap();
    let count = Cell::new(0_u32);
    let fsync = |_: &_| {
        count.set(count.get() + 1);
        Ok(())
    };
    let calls = Calls {
        fsync: &fsync,
        ..SYSTEM
    };
    assert_eq!(through(root, &plan(), &calls), Ok(None));
    // `aside`, its `d` and its `d/in`, and then `to` and its `d`.
    assert_eq!(count.get(), 5);

    fill(root);
    std::fs::remove_dir_all(root.join("to")).unwrap();
    std::fs::create_dir(root.join("to")).unwrap();
    let fsync = |_: &_| Err(Errno::IO);
    let calls = Calls {
        fsync: &fsync,
        ..SYSTEM
    };
    let unflushed = through(root, &plan(), &calls).unwrap();
    assert!(unflushed.is_some());
    assert_eq!(names(root), ["to"]);
    assert_eq!(names(&root.join("to")), ["a", "d", "z"]);
}

#[test]
fn what_was_moved_goes_back_where_a_later_name_is_refused() {
    for swapped in [false, true] {
        let dir = scratch(&format!("aside-undone-{swapped}"));
        let root = dir.path();
        fill(root);
        std::fs::create_dir_all(root.join("to/d")).unwrap();
        // The last name is refused once the others are in their place.
        let refused = Cell::new(false);
        let place = |from: &OwnedFd, name: &OsStr, to: &OwnedFd, new: &OsStr| {
            if name == "z" && !refused.replace(true) {
                if swapped {
                    // Made while the other stands, so it has a number of its own.
                    std::fs::write(root.join("theirs"), "theirs").unwrap();
                    std::fs::rename(root.join("theirs"), root.join("to/a")).unwrap();
                }
                return Err(Errno::IO);
            }
            (SYSTEM.place)(from, name, to, new)
        };
        let calls = Calls {
            place: &place,
            ..SYSTEM
        };
        let misplaced = through(root, &plan(), &calls).unwrap_err();
        assert_eq!(misplaced.at, ["z"]);
        assert_eq!(misplaced.why.unwrap().0, FilesErrorKind::Refused);
        assert_eq!(names(&root.join("to/d")), Vec::<String>::new());
        assert_eq!(names(&root.join("aside/d")), ["in", "y"]);
        if swapped {
            // What somebody put there since is theirs.
            assert_eq!(names(&root.join("to")), ["a", "d"]);
            assert_eq!(read(root, "to/a"), "theirs");
        } else {
            assert_eq!(names(&root.join("to")), ["d"]);
            assert_eq!(read(root, "aside/a"), "a");
        }
    }
}

#[test]
fn what_stands_in_the_way_is_seen_before_anything_is_moved() {
    let taken = |at: &[&str]| {
        let at = at.iter().map(|name| (*name).to_owned()).collect();
        Misplaced { at, why: None }
    };
    let dir = scratch("aside-checked");
    let root = dir.path();
    fill(root);
    std::fs::create_dir_all(root.join("to/d")).unwrap();
    std::fs::write(root.join("to/d/y"), "theirs").unwrap();
    assert_eq!(through(root, &plan(), &SYSTEM), Err(taken(&["y", "d"])));
    assert_eq!(names(&root.join("to")), ["d"]);

    let over = Plan {
        replaces: true,
        ..plan()
    };
    std::fs::create_dir(root.join("to/z")).unwrap();
    let refused = through(root, &over, &SYSTEM).unwrap_err();
    assert_eq!(refused.at, ["z"]);
    assert_eq!(refused.why.unwrap().0, FilesErrorKind::Refused);
    assert_eq!(names(&root.join("to")), ["d", "z"]);
    std::fs::remove_dir(root.join("to/z")).unwrap();
    assert_eq!(through(root, &over, &SYSTEM), Ok(None));
    assert_eq!(read(root, "to/d/y"), "y");

    // A file, or a link, where a directory is to go.
    fill(root);
    std::fs::remove_dir_all(root.join("to")).unwrap();
    std::fs::create_dir_all(root.join("to")).unwrap();
    for links in [false, true] {
        if links {
            std::fs::remove_file(root.join("to/d")).unwrap();
            std::os::unix::fs::symlink(root, root.join("to/d")).unwrap();
        } else {
            std::fs::write(root.join("to/d"), "d").unwrap();
        }
        let refused = through(root, &over, &SYSTEM).unwrap_err();
        assert_eq!(refused.at, ["d"]);
        assert_eq!(refused.why.unwrap().0, FilesErrorKind::Escaped);
        assert_eq!(names(&root.join("to")), ["d"]);
    }
}

#[test]
fn a_directory_that_is_there_is_held_to_be_the_writer_s_own_where_that_is_asked() {
    let dir = scratch("aside-owned");
    let root = dir.path();
    fill(root);
    std::fs::create_dir_all(root.join("to/d")).unwrap();
    let owned = Plan {
        kept: Kept::OWNER,
        ..plan()
    };
    let other = rustix::process::geteuid().as_raw() ^ 1;
    let writer = move || Uid::from_raw(other);
    let calls = Calls {
        writer: &writer,
        ..SYSTEM
    };
    let refused = through(root, &owned, &calls).unwrap_err();
    assert_eq!(refused.at, ["d"]);
    assert_eq!(refused.why.unwrap().0, FilesErrorKind::NotOwned);
    assert_eq!(names(&root.join("to")), ["d"]);
    assert_eq!(through(root, &owned, &SYSTEM), Ok(None));
}

#[test]
fn a_directory_is_given_what_the_archive_says_and_one_that_was_there_is_not() {
    let dir = scratch("aside-restored");
    let root = dir.path();
    fill(root);
    std::fs::create_dir_all(root.join("to/d")).unwrap();
    let restored = Restored {
        mode: Some(0o500),
        owner: Some((7, 8)),
        modified: None,
    };
    let directories = [b"d".to_vec(), b"d/in".to_vec()].map(|path| (path, restored));
    let giving = Plan {
        directories: BTreeMap::from(directories),
        ..plan()
    };
    let given = RefCell::new(Vec::new());
    let fchown = |here: &OwnedFd, user: Uid, group: Gid| {
        let number = fstat(here)?.st_ino;
        given
            .borrow_mut()
            .push((number, user.as_raw(), group.as_raw()));
        Ok(())
    };
    let calls = Calls {
        writer: &|| Uid::ROOT,
        fchown: &fchown,
        ..SYSTEM
    };
    let was = mode(&root.join("to/d"));
    assert_eq!(through(root, &giving, &calls), Ok(None));
    // Both were given away aside, the inner one first.
    assert_eq!(given.borrow().len(), 2);
    assert!(
        given
            .borrow()
            .iter()
            .all(|(_, user, group)| (*user, *group) == (7, 8))
    );
    assert_eq!(mode(&root.join("to/d/in")), 0o500);
    assert_eq!(mode(&root.join("to/d")), was);
    let open = std::os::unix::fs::PermissionsExt::from_mode(0o700);
    std::fs::set_permissions(root.join("to/d/in"), open).unwrap();
}

#[test]
fn nobody_but_root_gives_anything_away() {
    let dir = scratch("aside-person");
    let here = OwnedFd::from(std::fs::File::open(dir.path()).unwrap());
    let calls = Calls {
        writer: &|| Uid::from_raw(1000),
        fchown: &|_, _, _| panic!("nothing is given away"),
        ..SYSTEM
    };
    assert_eq!(hand(&here, (7, 8), &calls), Ok(()));
}

#[test]
fn a_path_lies_in_a_directory_by_whole_names() {
    assert!(lies_in(b"a/b", b"a") && lies_in(b"a", b"a"));
    assert!(!lies_in(b"ab", b"a") && !lies_in(b"a", b"a/b"));
}
