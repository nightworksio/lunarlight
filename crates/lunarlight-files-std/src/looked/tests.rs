//! The way a platform with no flag that refuses a link is walked, held on
//! Unix as well: what the platform answers that a test cannot bring about
//! is answered through calls of the test's own.
//!
//! Every test here runs on Windows and on Unix, but those marked for
//! Windows alone, each with what Unix has no way to bring about.

use std::cell::Cell;
use std::fs::OpenOptions;
use std::io::Error;
use std::path::Path;

use lunarlight_files::{FilesErrorKind, Kept};

use super::{
    Calls, SYSTEM, named, open, plain, read, reading, remove, remove_directory, removed_directory,
    stage, unfollowed, write, written,
};
use crate::tests::{below, link_directory, link_file, names, scratch};
use crate::{Directory, MOST_ATTEMPTS};

/// The reason a call to `path` was refused for, which must have been.
fn reason<T: std::fmt::Debug>(answered: Result<T, lunarlight_files::FilesError>) -> FilesErrorKind {
    answered.unwrap_err().reason()
}

/// What the platform answers where it refuses a call.
fn denied<T>() -> std::io::Result<T> {
    Err(Error::from(std::io::ErrorKind::PermissionDenied))
}

/// What Windows is asked to open a directory as a file is opened:
/// `FILE_FLAG_BACKUP_SEMANTICS`.
#[cfg(windows)]
const BACKUP_SEMANTICS: u32 = 0x0200_0000;

/// The directory `at`, opened as a file is. Unix opens one to be read as
/// it opens any file, and Windows only where it is asked to.
fn directory_opened(at: &Path) -> std::io::Result<std::fs::File> {
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    std::os::windows::fs::OpenOptionsExt::custom_flags(&mut options, BACKUP_SEMANTICS);
    options.open(at)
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
fn a_file_is_opened_where_there_is_one() {
    let made = scratch("looked-open");
    let files = Directory::new(made.path());
    let at = below("a");
    assert!(open(&files, &at, &|| ()).unwrap().is_none());
    std::fs::write(made.path().join("a"), "kept").unwrap();
    let file = open(&files, &at, &|| ()).unwrap().unwrap();
    assert_eq!(file.metadata().unwrap().len(), 4);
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
    std::fs::create_dir(dir.path().join("made")).unwrap();
    remove_directory(&files, &below("made"), &meanwhile).unwrap();
    assert_eq!(ran.get(), 4);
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
    link_file(&dir.path().join("target.txt"), &dir.path().join("link.txt"));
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
fn a_directory_is_taken_away_only_where_it_holds_nothing_and_never_as_a_link() {
    let dir = scratch("looked-remove-directory");
    std::fs::create_dir_all(dir.path().join("full/empty")).unwrap();
    let hollow = dir.path().join("hollow");
    std::fs::create_dir(&hollow).unwrap();
    link_directory(&hollow, &dir.path().join("linked"));
    let files = Directory::new(dir.path());
    let remove = |path: &str| remove_directory(&files, &below(path), &|| ());
    assert_eq!(reason(remove("full")), FilesErrorKind::Refused);
    assert_eq!(reason(remove("linked")), FilesErrorKind::Escaped);
    assert_eq!(remove("full/empty"), Ok(true));
    assert_eq!(remove("full/empty"), Ok(false));
    assert_eq!(remove("never/there"), Ok(false));
    assert_eq!(names(dir.path()), ["full", "hollow", "linked"]);

    // A look the platform refuses is a refusal, and a directory taken away
    // by another between the look and the removal is not there.
    let refused = refused_at("full");
    let looks_refused = Calls {
        look: &refused,
        ..SYSTEM
    };
    let removed = removed_directory(&files, &below("full"), &|| (), &looks_refused);
    assert_eq!(reason(removed), FilesErrorKind::Refused);
    let elsewhere = |_: &Path| std::fs::symlink_metadata(&hollow);
    let gone = Calls {
        look: &elsewhere,
        ..SYSTEM
    };
    let removed = removed_directory(&files, &below("gone"), &|| (), &gone);
    assert_eq!(removed, Ok(false));
    assert_eq!(names(dir.path()), ["full", "hollow", "linked"]);
}

#[test]
fn a_link_or_a_file_on_the_way_is_refused_for_every_call() {
    let dir = scratch("looked-on-the-way");
    let root = dir.path().join("root");
    std::fs::create_dir_all(dir.path().join("elsewhere")).unwrap();
    std::fs::create_dir(&root).unwrap();
    link_directory(&dir.path().join("elsewhere"), &root.join("linked"));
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
    // Unix says of a root past a file that a file is no directory. Windows
    // says that the path is not found, as it does of a root that is
    // missing, so nothing is there to read.
    let past = Directory::new(dir.path().join("file/below"));
    let unread = read(&past, &at, 8, &|| ());
    #[cfg(windows)]
    assert_eq!(unread, Ok(None));
    #[cfg(not(windows))]
    assert_eq!(reason(unread), FilesErrorKind::Refused);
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
    let open_folder = |_: &Path| directory_opened(&folder);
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
    assert_eq!(tries.get(), MOST_ATTEMPTS + 1);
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
fn a_file_that_cannot_be_written_is_taken_away_and_leaves_the_old_one() {
    let dir = scratch("looked-unwritten");
    let files = Directory::new(dir.path());
    let at = below("x.txt");
    write(&files, &at, b"x", Kept::SHARED, &|| ()).unwrap();
    // Opened to be read alone, so that the platform refuses to write to it.
    let unwritable = Calls {
        create: &|staged| {
            (SYSTEM.create)(staged)?;
            std::fs::File::open(staged)
        },
        ..SYSTEM
    };
    let wrote = written(&files, &at, b"y", Kept::SHARED, &|| (), &unwritable);
    assert_eq!(reason(wrote), FilesErrorKind::Refused);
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
    // What Windows reads as a drive, a drive and a name, a stream of a
    // file, a device, a name it cuts the end of and two steps is one name
    // on Unix, and never one there.
    for name in [
        "C:",
        "C:x",
        "f:stream",
        "kept.json:hidden",
        "kept.json::$DATA",
        "NUL",
        "con.txt",
        "kept.json.",
        "kept.json ",
        "a\\b",
    ] {
        assert_eq!(plain(name), cfg!(unix), "{name}");
    }
}

#[test]
fn a_name_windows_takes_as_a_file_s_holds_no_stream_no_device_and_no_end_it_drops() {
    for name in [
        "a",
        "kept.json",
        ".hidden",
        "..b",
        "a b",
        "caf\u{e9}",
        "nul0",
    ] {
        assert!(named(name), "{name}");
    }
    for name in [
        "kept.json:hidden",
        "kept.json::$DATA",
        "C:",
        "NUL",
        "nul",
        "con.txt",
        "COM1",
        "kept.json.",
        "kept.json ",
        "...",
        "a\\b",
        ".\\a",
        "a?",
        "",
    ] {
        assert!(!named(name), "{name:?}");
    }
}

#[test]
fn a_file_is_opened_and_made_as_the_platform_s_own_calls_do_where_no_link_stands() {
    let dir = scratch("looked-unfollowed");
    let at = dir.path().join("x.txt");
    let absent = unfollowed(OpenOptions::new().read(true)).open(&at);
    assert_eq!(absent.unwrap_err().kind(), std::io::ErrorKind::NotFound);
    let made = unfollowed(OpenOptions::new().write(true).create_new(true)).open(&at);
    assert!(made.is_ok());
    let again = (SYSTEM.create)(&at).unwrap_err();
    assert_eq!(again.kind(), std::io::ErrorKind::AlreadyExists);
    assert!((SYSTEM.open)(&at).is_ok());
}

#[test]
fn a_file_is_made_through_no_link_that_points_at_nothing() {
    let dir = scratch("looked-dangling");
    let root = dir.path().join("root");
    let elsewhere = dir.path().join("elsewhere");
    std::fs::create_dir(&root).unwrap();
    std::fs::create_dir(&elsewhere).unwrap();
    link_file(&elsewhere.join("made"), &root.join("pointer"));

    // The link is what stands at the name, so the name is taken, and no
    // file is made where the link points.
    let taken = (SYSTEM.create)(&root.join("pointer")).unwrap_err();
    assert_eq!(taken.kind(), std::io::ErrorKind::AlreadyExists);
    assert_eq!(names(&elsewhere), Vec::<String>::new());

    // A write puts its file in place of the link, and not where it points.
    let files = Directory::new(&root);
    write(&files, &below("pointer"), b"ours", Kept::SHARED, &|| ()).unwrap();
    assert_eq!(
        read(&files, &below("pointer"), 8, &|| ()),
        Ok(Some(b"ours".to_vec()))
    );
    assert_eq!(names(&elsewhere), Vec::<String>::new());
    assert_eq!(names(&root), ["pointer"]);
}

// Windows alone has a flag that opens a name as the link standing at it, so
// only there is a link put at the name after its look refused.
#[cfg(windows)]
#[test]
fn a_link_put_at_the_name_after_its_look_is_opened_as_itself_and_refused() {
    let dir = scratch("looked-link-swapped");
    let root = dir.path().join("root");
    std::fs::create_dir(&root).unwrap();
    let secret = dir.path().join("secret.txt");
    std::fs::write(&secret, "outside").unwrap();
    link_file(&secret, &root.join("x.txt"));
    let files = Directory::new(&root);
    // The look answers as it did of the plain file the link took the
    // place of.
    let before = |_: &Path| (SYSTEM.look)(&secret);
    let swapped = Calls {
        look: &before,
        ..SYSTEM
    };
    let unread = reading(&files, &below("x.txt"), 64, &|| (), &swapped);
    assert_eq!(reason(unread), FilesErrorKind::Escaped);
}

// A junction is Windows's own, and the link any user there may make.
#[cfg(windows)]
#[test]
fn a_junction_on_the_way_or_at_the_name_is_refused_for_every_call() {
    let dir = scratch("looked-junction");
    let root = dir.path().join("root");
    let elsewhere = dir.path().join("elsewhere");
    std::fs::create_dir(&root).unwrap();
    std::fs::create_dir(&elsewhere).unwrap();
    std::fs::write(elsewhere.join("kept.json"), "SECRET=kept").unwrap();
    crate::tests::junction(&elsewhere, &root.join("joined"));
    // The junction leads where it says, so a call that followed it would
    // reach the file.
    assert_eq!(
        std::fs::read(root.join("joined/kept.json")).unwrap(),
        b"SECRET=kept"
    );
    let files = Directory::new(&root);
    let through = below("joined/kept.json");
    assert_eq!(
        reason(read(&files, &through, 64, &|| ())),
        FilesErrorKind::Escaped
    );
    let wrote = write(&files, &through, b"x", Kept::SHARED, &|| ());
    assert_eq!(reason(wrote), FilesErrorKind::Escaped);
    assert_eq!(
        reason(remove(&files, &through, &|| ())),
        FilesErrorKind::Escaped
    );
    let at = below("joined");
    assert_eq!(
        reason(read(&files, &at, 64, &|| ())),
        FilesErrorKind::Escaped
    );
    assert_eq!(names(&elsewhere), ["kept.json"]);
    assert_eq!(
        std::fs::read(elsewhere.join("kept.json")).unwrap(),
        b"SECRET=kept"
    );
}

// On Unix each of these is one name, and a file's: Windows alone reads
// them as a drive, a stream, a device or another name.
#[cfg(windows)]
#[test]
fn what_windows_reads_as_more_than_a_name_is_refused_before_it_is_reached() {
    let dir = scratch("looked-windows-names");
    // A root as a program names one, so Windows reads each name as it
    // reads any.
    let root = crate::tests::spoken(dir.path());
    std::fs::create_dir(root.join("config")).unwrap();
    std::fs::write(root.join("config/kept.json"), "state").unwrap();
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
        "config:hidden/kept.json",
        "config/NUL",
        "config/con.txt",
        "COM1",
        "config/kept.json.",
        "config/kept.json ",
        "config./kept.json",
    ] {
        let at = below(path);
        let unread = read(&files, &at, 64, &|| ()).unwrap_err();
        assert_eq!(unread.reason(), FilesErrorKind::Escaped, "{path}");
        assert_eq!(
            unread.detail(),
            "a segment is not one name below its directory",
            "{path}"
        );
        let wrote = write(&files, &at, b"x", Kept::SHARED, &|| ());
        assert_eq!(reason(wrote), FilesErrorKind::Escaped, "{path}");
        assert_eq!(
            reason(remove(&files, &at, &|| ())),
            FilesErrorKind::Escaped,
            "{path}"
        );
    }
    assert_eq!(names(&root), ["config"]);
    assert_eq!(names(&root.join("config")), ["kept.json"]);
    assert_eq!(
        read(&files, &below("config/kept.json"), 64, &|| ()),
        Ok(Some(b"state".to_vec()))
    );
}

#[test]
fn a_file_is_staged_beside_its_place_and_lands_or_is_taken_away() {
    let made = scratch("looked-staged");
    let files = Directory::new(made.path());
    let at = below("a");
    let staged = || stage(&files, &at, Kept::SHARED, &|| ()).unwrap();
    let mut landed = staged();
    landed.add(&at, b"on").unwrap();
    landed.add(&at, b"e").unwrap();
    assert!(!made.path().join("a").exists());
    landed.land(&at).unwrap();
    assert_eq!(std::fs::read(made.path().join("a")).unwrap(), b"one");
    staged().take_away(&at).unwrap();
    assert_eq!(std::fs::read_dir(made.path()).unwrap().count(), 1);
    std::fs::remove_file(made.path().join("a")).unwrap();
    std::fs::create_dir(made.path().join("a")).unwrap();
    assert!(staged().land(&at).is_err());
    assert_eq!(std::fs::read_dir(made.path()).unwrap().count(), 1);
}

// Windows keeps the name of a file taken away while it is open.
#[cfg(unix)]
#[test]
fn a_staged_file_that_is_gone_is_taken_away_and_one_that_cannot_be_is_told() {
    let made = scratch("looked-taken-away");
    let files = Directory::new(made.path());
    let at = below("a");
    for (put_back, taken) in [(false, true), (true, false)] {
        let staged = stage(&files, &at, Kept::SHARED, &|| ()).unwrap();
        let hidden = made.path().join(&names(made.path())[0]);
        std::fs::remove_file(&hidden).unwrap();
        if put_back {
            std::fs::create_dir(&hidden).unwrap();
        }
        assert_eq!(staged.take_away(&at).is_ok(), taken);
    }
}
