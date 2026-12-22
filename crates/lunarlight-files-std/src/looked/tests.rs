//! The way a platform with no flag that refuses a link is walked, held on
//! Unix as well: what the platform answers that a test cannot bring about
//! is answered through calls of the test's own.

use std::cell::Cell;
use std::io::Error;
use std::os::unix::fs::symlink;
use std::path::Path;

use lunarlight_files::{FilesErrorKind, Kept};

use super::{Calls, SYSTEM, plain, read, reading, remove, write, written};
use crate::tests::{below, names, scratch};
use crate::{ATTEMPTS, Directory};

/// The reason a call to `path` was refused for, which must have been.
fn reason<T: std::fmt::Debug>(answered: Result<T, lunarlight_files::FilesError>) -> FilesErrorKind {
    answered.unwrap_err().reason()
}

/// What the platform answers where it refuses a call.
fn denied<T>() -> std::io::Result<T> {
    Err(Error::from(std::io::ErrorKind::PermissionDenied))
}

/// A look that the platform refuses at a path that ends in `name`.
fn refused_at(name: &str) -> impl Fn(&Path) -> std::io::Result<std::fs::Metadata> + '_ {
    move |at| {
        if at.ends_with(name) {
            denied()
        } else {
            (SYSTEM.look)(at)
        }
    }
}

#[test]
fn a_file_written_reads_back_whole_and_goes_when_taken_away() {
    let dir = scratch("looked-round");
    let files = Directory::new(dir.path());
    let at = below("config/settings.json");
    assert_eq!(read(&files, &at, 64, &|| ()), Ok(None));
    assert_eq!(remove(&files, &at, &|| ()), Ok(false));
    write(&files, &at, b"first", Kept::SHARED, &|| ()).unwrap();
    write(&files, &at, b"second", Kept::SHARED, &|| ()).unwrap();
    assert_eq!(read(&files, &at, 6, &|| ()), Ok(Some(b"second".to_vec())));
    assert_eq!(
        reason(read(&files, &at, 5, &|| ())),
        FilesErrorKind::TooLarge
    );
    // The write leaves the file alone beside nothing of its own.
    assert_eq!(names(&dir.path().join("config")), ["settings.json"]);
    assert_eq!(remove(&files, &at, &|| ()), Ok(true));
    assert_eq!(read(&files, &at, 64, &|| ()), Ok(None));
    assert_eq!(remove(&files, &at, &|| ()), Ok(false));
}

#[test]
fn each_call_runs_what_is_to_happen_meanwhile() {
    let dir = scratch("looked-meanwhile");
    let files = Directory::new(dir.path());
    let at = below("a.txt");
    let ran = Cell::new(0);
    let meanwhile = || ran.set(ran.get() + 1);
    write(&files, &at, b"a", Kept::SHARED, &meanwhile).unwrap();
    read(&files, &at, 8, &meanwhile).unwrap();
    remove(&files, &at, &meanwhile).unwrap();
    assert_eq!(ran.get(), 3);
}

#[test]
fn a_directory_is_made_only_where_the_write_says_so() {
    let dir = scratch("looked-making");
    let files = Directory::new(dir.path());
    let at = below("a/b/c.txt");
    let unmade = write(&files, &at, b"c", Kept::SHARED.making(false), &|| ());
    assert_eq!(reason(unmade), FilesErrorKind::Absent);
    assert_eq!(names(dir.path()), Vec::<String>::new());
    write(&files, &at, b"c", Kept::SHARED, &|| ()).unwrap();
    assert_eq!(read(&files, &at, 8, &|| ()), Ok(Some(b"c".to_vec())));
}

#[test]
fn what_is_not_a_plain_file_at_the_name_is_refused() {
    let dir = scratch("looked-not-plain");
    std::fs::write(dir.path().join("target.txt"), "outside").unwrap();
    symlink(dir.path().join("target.txt"), dir.path().join("link.txt")).unwrap();
    std::fs::create_dir(dir.path().join("folder")).unwrap();
    let files = Directory::new(dir.path());
    for name in ["link.txt", "folder"] {
        let read = read(&files, &below(name), 64, &|| ());
        assert_eq!(reason(read), FilesErrorKind::Escaped, "{name}");
    }
    // A directory standing at the name is no file to take away, nor one a
    // write lands in place of, and the write takes its own file away.
    assert_eq!(
        reason(remove(&files, &below("folder"), &|| ())),
        FilesErrorKind::Refused
    );
    let over = write(&files, &below("folder"), b"x", Kept::SHARED, &|| ());
    assert_eq!(reason(over), FilesErrorKind::Refused);
    assert_eq!(names(dir.path()), ["folder", "link.txt", "target.txt"]);
}

#[test]
fn a_link_or_a_file_on_the_way_is_refused_for_every_call() {
    let dir = scratch("looked-on-the-way");
    let root = dir.path().join("root");
    std::fs::create_dir_all(dir.path().join("elsewhere")).unwrap();
    std::fs::create_dir(&root).unwrap();
    symlink(dir.path().join("elsewhere"), root.join("linked")).unwrap();
    std::fs::write(root.join("plain"), "a file").unwrap();
    let files = Directory::new(&root);
    for step in ["linked", "plain"] {
        let at = below(&format!("{step}/x.txt"));
        assert_eq!(
            reason(read(&files, &at, 8, &|| ())),
            FilesErrorKind::Escaped
        );
        let wrote = write(&files, &at, b"x", Kept::SHARED, &|| ());
        assert_eq!(reason(wrote), FilesErrorKind::Escaped);
        assert_eq!(reason(remove(&files, &at, &|| ())), FilesErrorKind::Escaped);
    }
    assert_eq!(names(&dir.path().join("elsewhere")), Vec::<String>::new());
}

#[test]
fn a_root_that_is_missing_a_file_or_past_a_file_is_answered_by_what_it_is() {
    let dir = scratch("looked-root");
    let at = below("x.txt");
    let missing = Directory::new(dir.path().join("missing"));
    assert_eq!(read(&missing, &at, 8, &|| ()), Ok(None));
    let wrote = write(&missing, &at, b"x", Kept::SHARED, &|| ());
    assert_eq!(reason(wrote), FilesErrorKind::Absent);
    std::fs::write(dir.path().join("file"), "a file").unwrap();
    let file = Directory::new(dir.path().join("file"));
    assert_eq!(reason(read(&file, &at, 8, &|| ())), FilesErrorKind::Escaped);
    let past = Directory::new(dir.path().join("file/below"));
    assert_eq!(reason(read(&past, &at, 8, &|| ())), FilesErrorKind::Refused);
}

#[test]
fn a_look_the_platform_refuses_is_a_refusal() {
    let dir = scratch("looked-look");
    std::fs::create_dir(dir.path().join("a")).unwrap();
    std::fs::write(dir.path().join("a/x.txt"), "x").unwrap();
    let files = Directory::new(dir.path());
    let at = below("a/x.txt");
    let step = refused_at("a");
    let on_the_way = Calls {
        look: &step,
        ..SYSTEM
    };
    let looked = reading(&files, &at, 8, &|| (), &on_the_way);
    assert_eq!(reason(looked), FilesErrorKind::Refused);
    // A step that is there and cannot be looked at is not made over.
    let wrote = written(&files, &at, b"y", Kept::SHARED, &|| (), &on_the_way);
    assert_eq!(reason(wrote), FilesErrorKind::Refused);
    assert_eq!(read(&files, &at, 8, &|| ()), Ok(Some(b"x".to_vec())));
    let name = refused_at("x.txt");
    let at_the_name = Calls {
        look: &name,
        ..SYSTEM
    };
    let at_the_name = reading(&files, &at, 8, &|| (), &at_the_name);
    assert_eq!(reason(at_the_name), FilesErrorKind::Refused);
}

#[test]
fn a_file_gone_or_swapped_after_its_look_is_not_read() {
    let dir = scratch("looked-swapped");
    std::fs::write(dir.path().join("x.txt"), "x").unwrap();
    std::fs::create_dir(dir.path().join("folder")).unwrap();
    let files = Directory::new(dir.path());
    let at = below("x.txt");
    let gone = Calls {
        open: &|_| Err(Error::from(std::io::ErrorKind::NotFound)),
        ..SYSTEM
    };
    assert_eq!(reading(&files, &at, 8, &|| (), &gone), Ok(None));
    let refused = Calls {
        open: &|_| denied(),
        ..SYSTEM
    };
    let read = reading(&files, &at, 8, &|| (), &refused);
    assert_eq!(reason(read), FilesErrorKind::Refused);
    // A directory put at the name between the look and the open is opened
    // in its place, and is no plain file.
    let folder = dir.path().join("folder");
    let open_folder = |_: &Path| std::fs::File::open(&folder);
    let swapped = Calls {
        open: &open_folder,
        ..SYSTEM
    };
    let read = reading(&files, &at, 8, &|| (), &swapped);
    assert_eq!(reason(read), FilesErrorKind::Escaped);
}

#[test]
fn a_directory_put_on_the_way_as_it_is_made_is_refused() {
    let dir = scratch("looked-made");
    let files = Directory::new(dir.path());
    let at = below("a/x.txt");
    let raced = Calls {
        make: &|_| Err(Error::from(std::io::ErrorKind::AlreadyExists)),
        ..SYSTEM
    };
    let wrote = written(&files, &at, b"x", Kept::SHARED, &|| (), &raced);
    assert_eq!(reason(wrote), FilesErrorKind::Escaped);
    let refused = Calls {
        make: &|_| denied(),
        ..SYSTEM
    };
    let wrote = written(&files, &at, b"x", Kept::SHARED, &|| (), &refused);
    assert_eq!(reason(wrote), FilesErrorKind::Refused);
    assert_eq!(names(dir.path()), Vec::<String>::new());
}

#[test]
fn a_hidden_name_already_taken_is_passed_over_until_every_try_is_spent() {
    let dir = scratch("looked-hidden");
    let files = Directory::new(dir.path());
    let at = below("x.txt");
    let tries = Cell::new(0_u32);
    let taken_once = Calls {
        create: &|staged| {
            tries.set(tries.get() + 1);
            if tries.get() == 1 {
                Err(Error::from(std::io::ErrorKind::AlreadyExists))
            } else {
                (SYSTEM.create)(staged)
            }
        },
        ..SYSTEM
    };
    written(&files, &at, b"x", Kept::SHARED, &|| (), &taken_once).unwrap();
    assert_eq!(tries.get(), 2);
    assert_eq!(read(&files, &at, 8, &|| ()), Ok(Some(b"x".to_vec())));
    tries.set(0);
    let all_taken = Calls {
        create: &|_| {
            tries.set(tries.get() + 1);
            Err(Error::from(std::io::ErrorKind::AlreadyExists))
        },
        ..SYSTEM
    };
    let wrote = written(&files, &at, b"y", Kept::SHARED, &|| (), &all_taken);
    assert_eq!(reason(wrote), FilesErrorKind::Refused);
    assert_eq!(tries.get(), ATTEMPTS + 1);
    // Any other refusal ends the write at once.
    tries.set(0);
    let refused = Calls {
        create: &|_| {
            tries.set(tries.get() + 1);
            denied()
        },
        ..SYSTEM
    };
    let wrote = written(&files, &at, b"y", Kept::SHARED, &|| (), &refused);
    assert_eq!(reason(wrote), FilesErrorKind::Refused);
    assert_eq!(tries.get(), 1);
    assert_eq!(read(&files, &at, 8, &|| ()), Ok(Some(b"x".to_vec())));
    assert_eq!(names(dir.path()), ["x.txt"]);
}

#[test]
fn a_name_the_platform_reads_as_more_than_one_step_is_never_joined_to_the_root() {
    let dir = scratch("looked-not-plain");
    let files = Directory::new(dir.path());
    let at = below("config/kept.json");
    write(&files, &at, b"kept", Kept::OWNER, &|| ()).unwrap();
    // A platform that reads the directory's name as a drive, say.
    let drive = |name: &str| name != "config";
    let calls = Calls {
        plain: &drive,
        ..SYSTEM
    };
    let refused = reading(&files, &at, 8, &|| (), &calls).unwrap_err();
    assert_eq!(refused.reason(), FilesErrorKind::Escaped);
    assert_eq!(
        refused.detail(),
        "a segment is not one name below its directory"
    );
    // Read as the platform reads it, the same path is the file's.
    assert_eq!(
        reading(&files, &at, 8, &|| (), &SYSTEM),
        Ok(Some(b"kept".to_vec()))
    );
}

#[test]
fn a_segment_is_one_step_down_as_the_platform_reads_it() {
    for name in ["a", "a.txt", ".hidden", "..b", "a b", "caf\u{e9}"] {
        assert!(plain(name), "{name}");
    }
    for name in ["", ".", "..", "/", "a/b", "/a", "a/", "a/.", "./a"] {
        assert!(!plain(name), "{name}");
    }
    // What Windows reads as a drive, a drive and a name, a stream's file
    // and two steps is one name on Unix, and never one there.
    for name in ["C:", "C:x", "f:stream", "a\\b"] {
        assert_eq!(plain(name), cfg!(unix), "{name}");
    }
}
