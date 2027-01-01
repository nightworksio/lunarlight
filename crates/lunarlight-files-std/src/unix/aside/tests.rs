use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use lunarlight_files::{FilesErrorKind, Kept, Place};
use rustix::fd::OwnedFd;
use rustix::fs::{Gid, Mode, Uid, fstat};
use rustix::io::Errno;

use super::{Calls, Hidden, SYSTEM, hand, lies_in, still, take_old, take_old_through};
use crate::Directory;
use crate::aside::{Misplaced, Plan, Restored};
use crate::tests::{below, names, scratch};
use crate::unix::tests::mode;

/// A plan that writes over nothing and gives nothing.
fn plan() -> Plan {
    Plan {
        replaces: false,
        makes: true,
        directories: BTreeMap::new(),
        names: BTreeMap::new(),
    }
}

/// A hidden directory in `to` below `root`, filled, and where it is.
fn filled(root: &Path, kept: Kept) -> (Hidden, PathBuf) {
    let to = below("to");
    let hidden = Hidden::make(&Directory::new(root), Place::Below(&to), kept);
    let hidden = hidden.unwrap().unwrap();
    assert_eq!(hidden.stood, 1);
    for (path, holds) in [("a", "a"), ("d/in/x", "x"), ("d/y", "y"), ("z", "z")] {
        let made = hidden.create(&below(path), Kept::SHARED).unwrap();
        std::io::Write::write_all(&mut made.unwrap(), holds.as_bytes()).unwrap();
        assert!(hidden.create(&below(path), Kept::SHARED).unwrap().is_none());
    }
    let at = root.join("to").join(&hidden.name);
    (hidden, at)
}

/// Puts what [`filled`] makes into the directory `to` below `root`, through
/// `calls`.
fn through(root: &Path, plan: &Plan, calls: &Calls<'_>) -> Result<Option<String>, Misplaced> {
    filled(root, Kept::SHARED).0.put_through(plan, calls)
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
    // The hidden one, its `d` and its `d/in`, and then `to` and its `d`.
    assert_eq!(count.get(), 5);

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
        if swapped {
            // What somebody put there since is theirs.
            assert_eq!(names(&root.join("to")), ["a", "d"]);
            assert_eq!(read(root, "to/a"), "theirs");
        } else {
            assert_eq!(names(&root.join("to")), ["d"]);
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
fn a_directory_gone_into_is_held_to_be_the_writer_s_own_by_the_handle_it_is_gone_into_by() {
    let own = rustix::process::geteuid();
    let other = Uid::from_raw(own.as_raw() ^ 1);
    // Somebody else's from the start, and from the moment after it was looked
    // at, as its name is found taken.
    for late in [false, true] {
        let dir = scratch(&format!("aside-owned-{late}"));
        let root = dir.path();
        std::fs::create_dir_all(root.join("to/d")).unwrap();
        let (hidden, _) = filled(root, Kept::OWNER.with_directory_mode(0o755));
        let swapped = Cell::new(!late);
        let place = |from: &OwnedFd, name: &OsStr, to: &OwnedFd, new: &OsStr| {
            if name == "d" {
                swapped.set(true);
            }
            (SYSTEM.place)(from, name, to, new)
        };
        let writer = || if swapped.get() { other } else { own };
        let calls = Calls {
            place: &place,
            writer: &writer,
            ..SYSTEM
        };
        let refused = hidden.put_through(&plan(), &calls).unwrap_err();
        assert_eq!(refused.at, ["d"], "{late}");
        assert_eq!(refused.why.unwrap().0, FilesErrorKind::NotOwned);
        assert_eq!(names(&root.join("to")), ["d"], "{late}");
        assert_eq!(names(&root.join("to/d")), Vec::<String>::new());
    }
    let dir = scratch("aside-owned-way");
    std::fs::create_dir(dir.path().join("to")).unwrap();
    let (files, to) = (Directory::new(dir.path()), below("to"));
    let writer = move || other;
    let calls = Calls {
        writer: &writer,
        ..SYSTEM
    };
    let refused = Hidden::make_through(&files, Place::Below(&to), Kept::OWNER, &calls);
    assert_eq!(refused.err().unwrap().reason(), FilesErrorKind::NotOwned);
    assert_eq!(names(&dir.path().join("to")), Vec::<String>::new());
}

#[test]
fn another_directory_put_at_the_hidden_name_as_it_is_made_is_refused_and_left() {
    for swaps in ["full", "link", "not the writer's"] {
        let dir = scratch("aside-hidden-swapped");
        let root = dir.path();
        std::fs::create_dir(root.join("theirs")).unwrap();
        std::fs::write(root.join("theirs/kept"), "kept").unwrap();
        let make = |here: &OwnedFd, name: &OsStr, bits: Mode| {
            (SYSTEM.make)(here, name, bits)?;
            let at = root.join(name);
            match swaps {
                "full" => {
                    std::fs::rename(&at, root.join("away")).unwrap();
                    std::fs::rename(root.join("theirs"), &at).unwrap();
                }
                "link" => {
                    std::fs::rename(&at, root.join("away")).unwrap();
                    std::os::unix::fs::symlink(root.join("theirs"), &at).unwrap();
                }
                _ => {}
            }
            Ok(())
        };
        let own = rustix::process::geteuid().as_raw();
        let writer = move || {
            Uid::from_raw(if swaps.starts_with("not") {
                own ^ 1
            } else {
                own
            })
        };
        let calls = Calls {
            make: &make,
            writer: &writer,
            ..SYSTEM
        };
        let hidden = Hidden::make_through(&Directory::new(root), Place::Root, Kept::SHARED, &calls);
        assert_eq!(
            hidden.err().unwrap().reason(),
            FilesErrorKind::Escaped,
            "{swaps}"
        );
        let held = names(root).into_iter().find(|name| {
            std::fs::read_to_string(root.join(name).join("kept")).is_ok_and(|kept| kept == "kept")
        });
        assert!(held.is_some(), "{swaps}");
    }
}

#[test]
fn a_hidden_directory_that_is_swapped_is_still_the_one_that_was_made() {
    for puts in [true, false] {
        let dir = scratch(&format!("aside-swapped-{puts}"));
        let root = dir.path();
        std::fs::create_dir(root.join("to")).unwrap();
        let (hidden, at) = filled(root, Kept::SHARED);
        std::fs::rename(&at, root.join("away")).unwrap();
        std::fs::create_dir(&at).unwrap();
        std::fs::write(at.join("theirs"), "theirs").unwrap();
        // What is made since goes into its own, and so does what is put.
        assert!(
            hidden
                .create(&below("late"), Kept::SHARED)
                .unwrap()
                .is_some()
        );
        assert_eq!(names(&at), ["theirs"]);
        let name = at.file_name().unwrap().to_str().unwrap().to_owned();
        if puts {
            assert_eq!(hidden.put_through(&plan(), &SYSTEM), Ok(None));
            assert_eq!(
                names(&root.join("to")),
                [name.as_str(), "a", "d", "late", "z"]
            );
        } else {
            hidden.take_away();
            assert_eq!(names(&root.join("to")), [name]);
        }
        // The one at its name is somebody else's, and its own was emptied.
        assert_eq!(read(&at, "theirs"), "theirs");
        assert_eq!(names(&root.join("away")), Vec::<String>::new());
    }
}

#[test]
fn what_is_swapped_in_as_something_is_moved_back_is_not_taken_away() {
    let dir = scratch("aside-undone-swapped");
    let root = dir.path();
    std::fs::create_dir(root.join("to")).unwrap();
    std::fs::create_dir(root.join("theirs")).unwrap();
    std::fs::write(root.join("theirs/kept"), "kept").unwrap();
    let step = Cell::new(0_u32);
    // `d` is moved, `z` is refused, and as `d` is moved back another directory
    // stands at its name.
    let place = |from: &OwnedFd, name: &OsStr, to: &OwnedFd, new: &OsStr| {
        if name == "z" {
            step.set(1);
            return Err(Errno::IO);
        }
        if name == "d" && step.get() == 1 {
            step.set(2);
            std::fs::rename(root.join("to/d"), root.join("away")).unwrap();
            std::fs::rename(root.join("theirs"), root.join("to/d")).unwrap();
        }
        (SYSTEM.place)(from, name, to, new)
    };
    let calls = Calls {
        place: &place,
        ..SYSTEM
    };
    let refused = through(root, &plan(), &calls).unwrap_err();
    assert_eq!(refused.at, ["z"]);
    assert_eq!(step.get(), 2);
    assert_eq!(names(&root.join("to")), ["d"]);
    assert_eq!(read(root, "to/d/kept"), "kept");
}

#[test]
fn a_directory_put_at_a_name_after_the_move_keeps_its_mode() {
    let dir = scratch("aside-tightened-swapped");
    let root = dir.path();
    std::fs::create_dir(root.join("to")).unwrap();
    std::fs::create_dir(root.join("theirs")).unwrap();
    let was = mode(&root.join("theirs"));
    let to = std::fs::metadata(root.join("to")).unwrap();
    let to = std::os::unix::fs::MetadataExt::ino(&to);
    let fsync = |here: &OwnedFd| {
        if fstat(here)?.st_ino == to {
            std::fs::rename(root.join("to/d"), root.join("away")).unwrap();
            std::fs::rename(root.join("theirs"), root.join("to/d")).unwrap();
        }
        Ok(())
    };
    let calls = Calls {
        fsync: &fsync,
        ..SYSTEM
    };
    let shut = Restored {
        mode: Some(0o500),
        ..Restored::default()
    };
    let giving = Plan {
        directories: BTreeMap::from([(b"d".to_vec(), shut)]),
        ..plan()
    };
    let answered = through(root, &giving, &calls);
    assert!(answered.unwrap().is_some(), "one was not found again");
    assert_eq!(mode(&root.join("to/d")), was);
}

#[test]
fn a_tree_is_swept_as_it_was_looked_at_and_another_at_its_name_is_left() {
    let dir = scratch("aside-old");
    let root = dir.path();
    let files = Directory::new(root);
    let (old, later) = (below("old"), SystemTime::now() + Duration::from_hours(1));
    std::fs::create_dir_all(root.join("old/in")).unwrap();
    std::fs::write(root.join("old/in/a"), "a").unwrap();
    assert_eq!(take_old(&files, &old, SystemTime::UNIX_EPOCH), Ok(false));
    let swaps = || {
        std::fs::rename(root.join("old"), root.join("away")).unwrap();
        std::fs::create_dir(root.join("old")).unwrap();
        std::fs::write(root.join("old/new"), "new").unwrap();
    };
    let refused = take_old_through(&files, &old, later, &swaps).unwrap_err();
    assert_eq!(refused.reason(), FilesErrorKind::Escaped);
    assert_eq!(read(root, "old/new"), "new");
    assert_eq!(names(&root.join("away")), Vec::<String>::new());
    assert_eq!(take_old(&files, &old, later), Ok(true));
    assert_eq!(take_old(&files, &old, later), Ok(false));
    assert_eq!(take_old(&files, &below("absent/in"), later), Ok(false));
    std::os::unix::fs::symlink(root.join("away"), root.join("old")).unwrap();
    assert!(take_old(&files, &old, later).is_err());
    assert_eq!(names(root), ["away", "old"]);
}

#[test]
fn the_hidden_directory_is_its_maker_s_alone_and_what_is_in_it_goes_to_the_one_above() {
    let dir = scratch("aside-heir");
    let root = dir.path();
    std::fs::create_dir(root.join("to")).unwrap();
    let (mut hidden, at) = filled(root, Kept::SHARED);
    assert_eq!(mode(&at), 0o700);
    assert_eq!(hidden.heir, None);
    // As root would be told to, and with a system that lets it.
    hidden.heir = Some((Uid::from_raw(7), Gid::from_raw(8)));
    let given = Cell::new(None);
    let fchown = |_: &OwnedFd, user: Uid, group: Gid| {
        given.set(Some((user.as_raw(), group.as_raw())));
        Ok(())
    };
    let calls = Calls {
        writer: &|| Uid::ROOT,
        fchown: &fchown,
        ..SYSTEM
    };
    let making = crate::unix::Making {
        heir: hidden.heir,
        ..crate::unix::Making::new(Kept::SHARED.inheriting_owner(true), &calls)
    };
    let made = crate::unix::made::opened_at(&hidden.here, &below("given"), making);
    assert!(made.unwrap().is_some());
    assert_eq!(given.get(), Some((7, 8)));
}

#[test]
fn a_directory_is_given_what_the_archive_says_and_one_that_was_there_is_not() {
    let dir = scratch("aside-restored");
    let root = dir.path();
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

#[test]
fn what_was_taken_away_since_its_name_was_read_is_nothing_and_no_other_refusal_is() {
    assert_eq!(still(Ok(1)), Ok(Some(1)));
    assert_eq!(still(Err::<u32, _>(Errno::NOENT)), Ok(None));
    assert_eq!(still(Err::<u32, _>(Errno::ACCESS)), Err(Errno::ACCESS));
}

#[test]
fn a_hidden_name_that_is_taken_is_told_from_one_that_is_refused() {
    let dir = scratch("aside-made");
    let files = Directory::new(dir.path());
    let made = |error: Errno| {
        let calls = Calls {
            make: &move |_, _, _| Err(error),
            ..SYSTEM
        };
        let made = Hidden::make_through(&files, Place::Root, Kept::SHARED, &calls);
        made.map(|made| made.is_some())
    };
    assert_eq!(made(Errno::EXIST), Ok(false));
    let refused = made(Errno::ACCESS).unwrap_err();
    assert_eq!(refused.reason(), FilesErrorKind::Refused);
}

/// The system lets a program give what is its own to itself, whoever it is.
#[test]
fn a_file_is_given_by_its_handle() {
    let dir = scratch("aside-given");
    let here = OwnedFd::from(std::fs::File::open(dir.path()).unwrap());
    let was = fstat(&here).unwrap();
    let (user, group) = (Uid::from_raw(was.st_uid), Gid::from_raw(was.st_gid));
    assert_eq!((SYSTEM.fchown)(&here, user, group), Ok(()));
    let now = fstat(&here).unwrap();
    assert_eq!((now.st_uid, now.st_gid), (was.st_uid, was.st_gid));
}

#[test]
fn a_directory_no_archive_names_is_made_only_where_the_caller_says_so() {
    let dir = scratch("aside-named");
    let root = dir.path();
    std::fs::create_dir(root.join("to")).unwrap();
    let naming = |named: &[&[u8]]| {
        let named = named
            .iter()
            .map(|path| (path.to_vec(), Restored::default()));
        Plan {
            makes: false,
            directories: named.collect(),
            ..plan()
        }
    };
    for (named, at) in [
        (&[][..], &["d"][..]),
        (&[b"d".as_slice()][..], &["in", "d"][..]),
    ] {
        let refused = through(root, &naming(named), &SYSTEM).unwrap_err();
        assert_eq!(refused.at, at);
        assert_eq!(refused.why.unwrap().0, FilesErrorKind::Absent);
        assert_eq!(names(&root.join("to")), Vec::<String>::new());
    }
    assert_eq!(through(root, &naming(&[b"d", b"d/in"]), &SYSTEM), Ok(None));
    assert_eq!(names(&root.join("to/d")), ["in", "y"]);
}

/// A name that is no text is given aside, where a file the archive names so
/// stands in its way, or the system refuses it.
#[test]
fn a_name_given_aside_is_taken_or_refused_as_any_other() {
    for (refuses, kind) in [(false, None), (true, Some(FilesErrorKind::Refused))] {
        let dir = scratch(&format!("aside-given-{refuses}"));
        let root = dir.path();
        std::fs::create_dir(root.join("to")).unwrap();
        let given = Plan {
            names: BTreeMap::from([((Vec::new(), "z".to_owned()), b"a".to_vec())]),
            ..plan()
        };
        let place = |from: &OwnedFd, name: &OsStr, to: &OwnedFd, new: &OsStr| {
            if refuses {
                return Err(Errno::IO);
            }
            (SYSTEM.place)(from, name, to, new)
        };
        let calls = Calls {
            place: &place,
            ..SYSTEM
        };
        let refused = through(root, &given, &calls).unwrap_err();
        assert_eq!(refused.at, ["a"]);
        assert_eq!(refused.why.map(|why| why.0), kind);
        assert_eq!(names(&root.join("to")), Vec::<String>::new());
    }
}

/// A file named by a link has both names until the old one is taken away, and
/// where that is refused it is left with neither at its place.
#[test]
fn a_file_whose_old_name_cannot_be_taken_away_is_not_at_its_place() {
    let dir = scratch("aside-both");
    let root = dir.path();
    std::fs::create_dir(root.join("to")).unwrap();
    let link = |from: &OwnedFd, name: &OsStr, to: &OwnedFd, new: &OsStr| {
        (SYSTEM.link)(from, name, to, new)?;
        rustix::fs::unlinkat(from, name, rustix::fs::AtFlags::empty())
    };
    let calls = Calls {
        link: &link,
        ..UNPLACED
    };
    let refused = through(root, &plan(), &calls).unwrap_err();
    assert_eq!(refused.at, ["a"]);
    assert_eq!(refused.why.unwrap().0, FilesErrorKind::Absent);
    assert_eq!(names(&root.join("to")), Vec::<String>::new());
}

/// Somebody puts a file at a name once it was looked at, and takes the
/// directory away that others were moved into: theirs is refused and left, and
/// what cannot be reached is not moved back.
#[test]
fn what_is_put_or_taken_away_since_it_was_looked_at_is_left() {
    let dir = scratch("aside-late");
    let root = dir.path();
    std::fs::create_dir_all(root.join("to/d")).unwrap();
    let place = |from: &OwnedFd, name: &OsStr, to: &OwnedFd, new: &OsStr| {
        if name == "z" {
            std::fs::write(root.join("to/z"), "theirs").unwrap();
            std::fs::rename(root.join("to/d"), root.join("away")).unwrap();
        }
        (SYSTEM.place)(from, name, to, new)
    };
    let calls = Calls {
        place: &place,
        ..SYSTEM
    };
    let refused = through(root, &plan(), &calls).unwrap_err();
    assert_eq!((refused.at, refused.why), (vec!["z".to_owned()], None));
    assert_eq!(names(&root.join("to")), ["z"]);
    assert_eq!(read(root, "to/z"), "theirs");
    assert_eq!(names(&root.join("away")), ["in", "y"]);
}

mod shut;
