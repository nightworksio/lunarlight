use std::ffi::OsStr;
use std::os::unix::fs::MetadataExt as _;
use std::path::Path;

use rustix::fd::OwnedFd;
use rustix::fs::{Mode, OFlags, fstat, open};
use rustix::io::Errno;

use super::{Hollow, Placed, is_hollow, placed};
use crate::tests::{names, scratch};
use crate::unix::{Calls, SYSTEM};

/// `directory`, held open.
fn held(directory: &Path) -> OwnedFd {
    open(
        directory,
        OFlags::DIRECTORY | OFlags::RDONLY | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .unwrap()
}

/// What giving `old` in `directory` the name `new` answers, through `calls`.
fn given(directory: &Path, calls: &Calls<'_>) -> rustix::io::Result<Placed> {
    let here = held(directory);
    let looked = fstat(open(directory.join("old"), OFlags::RDONLY, Mode::empty()).unwrap());
    let hollow = Hollow::Taken(Mode::RUSR | Mode::WUSR);
    placed(
        (&here, OsStr::new("old")),
        (&here, OsStr::new("new")),
        &looked.unwrap(),
        hollow,
        calls,
    )
}

fn unknown(_: &OwnedFd, _: &OsStr, _: &OwnedFd, _: &OsStr) -> rustix::io::Result<()> {
    Err(Errno::NOSYS)
}

const UNPLACED: Calls<'static> = Calls {
    place: &unknown,
    ..SYSTEM
};

const BARE: Calls<'static> = Calls {
    link: &unknown,
    ..UNPLACED
};

#[test]
fn a_name_is_given_by_a_link_where_there_is_no_such_rename() {
    for errno in super::UNKNOWN {
        let dir = scratch("placed-linked");
        dir.write("old", "state").unwrap();
        let place = move |_: &_, _: &OsStr, _: &_, _: &OsStr| Err(errno);
        let calls = Calls {
            place: &place,
            ..SYSTEM
        };
        assert_eq!(given(dir.path(), &calls), Ok(Placed::Both), "{errno:?}");
        assert_eq!(names(dir.path()), ["new", "old"]);
        assert_eq!(dir.path().join("new").metadata().unwrap().nlink(), 2);
        // Asked again, it has the names it had: the new one is taken.
        assert_eq!(given(dir.path(), &calls), Err(Errno::EXIST), "{errno:?}");
    }
}

#[test]
fn any_other_refusal_of_the_rename_is_the_answer() {
    let dir = scratch("placed-refused");
    dir.write("old", "state").unwrap();
    let place = |_: &_, _: &OsStr, _: &_, _: &OsStr| Err(Errno::XDEV);
    let calls = Calls {
        place: &place,
        ..SYSTEM
    };
    assert_eq!(given(dir.path(), &calls), Err(Errno::XDEV));
    assert_eq!(names(dir.path()), ["old"]);
}

#[test]
fn a_link_that_was_made_and_whose_answer_was_lost_is_made() {
    let dir = scratch("placed-answer-lost");
    dir.write("old", "state").unwrap();
    let link = |from: &OwnedFd, name: &OsStr, to: &OwnedFd, new: &OsStr| {
        (SYSTEM.link)(from, name, to, new)?;
        Err(Errno::EXIST)
    };
    let calls = Calls {
        link: &link,
        ..UNPLACED
    };
    assert_eq!(given(dir.path(), &calls), Ok(Placed::Both));
}

#[test]
fn a_name_taken_by_an_empty_file_first_is_the_file_s_once_it_is_moved() {
    let dir = scratch("placed-hollow");
    dir.write("old", "state").unwrap();
    assert_eq!(given(dir.path(), &BARE), Ok(Placed::Moved));
    assert_eq!(names(dir.path()), ["new"]);
    dir.write("old", "other").unwrap();
    assert_eq!(given(dir.path(), &BARE), Err(Errno::EXIST));
    let left = std::fs::read(dir.path().join("new")).unwrap();
    assert_eq!(left, b"state");
}

#[test]
fn what_is_written_at_the_name_once_it_is_taken_is_left() {
    let dir = scratch("placed-written");
    dir.write("old", "state").unwrap();
    let create = |here: &OwnedFd, name: &OsStr, bits| {
        let made = (SYSTEM.create)(here, name, bits)?;
        dir.write(name, "theirs").unwrap();
        Ok(made)
    };
    let calls = Calls {
        create: &create,
        ..BARE
    };
    assert_eq!(given(dir.path(), &calls), Err(Errno::EXIST));
    let left = std::fs::read(dir.path().join("new")).unwrap();
    assert_eq!(left, b"theirs");
}

#[test]
fn the_empty_file_or_directory_goes_where_the_move_over_it_is_refused() {
    let dir = scratch("placed-unmoved");
    dir.write("old", "state").unwrap();
    // What was to be moved is gone by then.
    let create = |here: &OwnedFd, name: &OsStr, bits| {
        std::fs::remove_file(dir.path().join("old")).unwrap();
        (SYSTEM.create)(here, name, bits)
    };
    let calls = Calls {
        create: &create,
        ..BARE
    };
    assert_eq!(given(dir.path(), &calls), Err(Errno::NOENT));
    assert_eq!(names(dir.path()), Vec::<String>::new());

    // A directory is not moved into itself, whoever asks.
    std::fs::create_dir(dir.path().join("old")).unwrap();
    let (here, inside) = (held(dir.path()), held(&dir.path().join("old")));
    let looked = fstat(&inside).unwrap();
    let moved = placed(
        (&here, OsStr::new("old")),
        (&inside, OsStr::new("new")),
        &looked,
        Hollow::Taken(Mode::empty()),
        &BARE,
    );
    assert_eq!(moved, Err(Errno::INVAL));
    assert_eq!(names(&dir.path().join("old")), Vec::<String>::new());
}

#[test]
fn an_empty_plain_file_alone_is_hollow() {
    let dir = scratch("placed-is-hollow");
    dir.write("full", "x").unwrap();
    dir.write("empty", "").unwrap();
    std::fs::create_dir(dir.path().join("directory")).unwrap();
    std::os::unix::fs::symlink("empty", dir.path().join("link")).unwrap();
    let here = held(dir.path());
    for (name, hollow) in [
        ("full", false),
        ("empty", true),
        ("directory", false),
        ("link", false),
        ("absent", false),
    ] {
        assert_eq!(is_hollow((&here, OsStr::new(name))), hollow, "{name}");
    }
}

mod empty;
