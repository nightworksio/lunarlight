use std::ffi::{CString, OsStr};
use std::os::unix::ffi::OsStrExt as _;
use std::os::unix::fs::symlink;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use lunarlight_files::{EntryKind, FilesError, FilesErrorKind, Kept, Place};
use rustix::fs::{CWD, Mode, OFlags, openat};

use super::{at, entered, exists, list, modified, told, whole};
use crate::Directory;
use crate::tests::{below, project, scratch, shown, untouched};
use crate::unix::tests::pipe;

fn reason<T: std::fmt::Debug>(answered: Result<T, FilesError>) -> FilesErrorKind {
    answered.unwrap_err().reason()
}

/// A name longer than any file system takes, which the platform refuses to
/// look at.
fn too_long() -> String {
    "n".repeat(4096)
}

#[test]
fn a_file_and_a_directory_stand_at_their_names_and_nothing_at_any_other() {
    let (_dir, root, _elsewhere) = project("exists");
    let files = Directory::new(&root);
    assert_eq!(files.exists_blocking(&below("config/kept.json")), Ok(true));
    assert_eq!(files.exists_blocking(&below("config")), Ok(true));
    assert_eq!(files.exists_blocking(&below("config/absent")), Ok(false));
    assert_eq!(files.exists_blocking(&below("nowhere/absent")), Ok(false));
    assert_eq!(
        Directory::new(root.join("absent")).exists_blocking(&below("kept")),
        Ok(false)
    );
}

#[test]
fn a_link_or_a_pipe_at_the_name_is_refused_and_never_opened() {
    let (_dir, root, elsewhere) = project("exists-link");
    symlink(elsewhere.join("kept.json"), root.join("pointer")).unwrap();
    symlink(&elsewhere, root.join("linked")).unwrap();
    pipe(&root.join("pipe"));
    let files = Directory::new(&root);

    let link = files.exists_blocking(&below("pointer")).unwrap_err();
    assert_eq!(
        (link.reason(), link.detail()),
        (FilesErrorKind::Escaped, "a link stands at its name")
    );
    assert_eq!(
        reason(files.exists_blocking(&below("linked"))),
        FilesErrorKind::Escaped
    );
    assert_eq!(
        reason(files.exists_blocking(&below("pipe"))),
        FilesErrorKind::Escaped
    );
    for through in ["linked/kept.json", "config/kept.json/below"] {
        assert_eq!(
            reason(files.exists_blocking(&below(through))),
            FilesErrorKind::Escaped,
            "{through}"
        );
        assert_eq!(
            reason(files.modified_blocking(&below(through))),
            FilesErrorKind::Escaped,
            "{through}"
        );
    }
    assert_eq!(
        reason(files.modified_blocking(&below("pointer"))),
        FilesErrorKind::Escaped
    );
    assert!(untouched(&elsewhere));
}

#[test]
fn a_look_the_platform_refuses_says_so() {
    let (_dir, root, _elsewhere) = project("exists-refused");
    let files = Directory::new(&root);
    let long = below(&format!("config/{}", too_long()));
    assert_eq!(
        reason(files.exists_blocking(&long)),
        FilesErrorKind::Refused
    );
    assert_eq!(
        reason(files.modified_blocking(&long)),
        FilesErrorKind::Refused
    );
}

#[test]
fn a_link_swapped_in_at_the_name_after_its_directory_was_reached_is_refused() {
    let (dir, root, elsewhere) = project("exists-race-name");
    let aside = dir.path().join("aside.json");
    let swap = || {
        std::fs::rename(root.join("config/kept.json"), &aside).unwrap();
        symlink(elsewhere.join("kept.json"), root.join("config/kept.json")).unwrap();
    };
    let files = Directory::new(&root);
    let seen = exists(&files, &below("config/kept.json"), &swap);
    assert_eq!(reason(seen), FilesErrorKind::Escaped);
    assert!(untouched(&elsewhere));
}

#[test]
fn a_link_swapped_in_above_after_it_was_reached_shows_nothing_outside() {
    let (dir, root, elsewhere) = project("exists-race-above");
    std::fs::write(elsewhere.join("only-there"), "x").unwrap();
    let aside = dir.path().join("aside");
    let swap = || {
        std::fs::rename(root.join("config"), &aside).unwrap();
        symlink(&elsewhere, root.join("config")).unwrap();
    };
    let files = Directory::new(&root);
    assert_eq!(
        exists(&files, &below("config/only-there"), &swap),
        Ok(false)
    );
    std::fs::remove_file(root.join("config")).unwrap();
    std::fs::rename(&aside, root.join("config")).unwrap();
    assert_eq!(exists(&files, &below("config/kept.json"), &swap), Ok(true));
}

#[test]
fn a_time_is_told_as_the_platform_keeps_it_before_1970_too() {
    let (_dir, root, _elsewhere) = project("modified");
    let files = Directory::new(&root);
    let kept = below("config/kept.json");
    let file = std::fs::File::options()
        .write(true)
        .open(root.join("config/kept.json"))
        .unwrap();
    for time in [
        UNIX_EPOCH + Duration::new(1_800_000_000, 500_000_000),
        UNIX_EPOCH + Duration::from_secs(1),
        UNIX_EPOCH - Duration::from_hours(24),
    ] {
        file.set_modified(time).unwrap();
        assert_eq!(files.modified_blocking(&kept), Ok(Some(time)));
    }
    let directory = files.modified_blocking(&below("config")).unwrap().unwrap();
    assert!(directory > UNIX_EPOCH + Duration::from_secs(1_600_000_000));
    assert_eq!(files.modified_blocking(&below("config/absent")), Ok(None));
    assert_eq!(files.modified_blocking(&below("nowhere/absent")), Ok(None));
}

#[test]
fn a_link_swapped_in_at_the_name_is_told_no_time() {
    let (dir, root, elsewhere) = project("modified-race");
    let aside = dir.path().join("aside.json");
    let swap = || {
        std::fs::rename(root.join("config/kept.json"), &aside).unwrap();
        symlink(elsewhere.join("kept.json"), root.join("config/kept.json")).unwrap();
    };
    let told = modified(&Directory::new(&root), &below("config/kept.json"), &swap);
    assert_eq!(reason(told), FilesErrorKind::Escaped);
}

#[test]
fn a_time_is_counted_from_1970_either_way_and_refused_where_no_clock_holds_it() {
    let after = at(Some(5), Some(500_000_000)).unwrap();
    assert_eq!(after, UNIX_EPOCH + Duration::new(5, 500_000_000));
    let before = at(Some(-5), Some(250_000_000)).unwrap();
    assert_eq!(
        before,
        UNIX_EPOCH - Duration::from_secs(5) + Duration::from_millis(250)
    );
    assert_eq!(at(Some(0), Some(0)), Some(UNIX_EPOCH));
    assert_eq!(at(None, Some(0)), None);
    assert_eq!(at(Some(0), None), None);
    assert_eq!(at(Some(i64::MAX), Some(u32::MAX)), None);

    let path = below("config/kept.json");
    assert_eq!(
        told(&path, Some(1), Some(0)),
        Ok(UNIX_EPOCH + Duration::from_secs(1))
    );
    let untold = told(&path, None, Some(0)).unwrap_err();
    assert_eq!(untold.reason(), FilesErrorKind::Refused);
    assert_eq!(untold.path(), "config/kept.json");
    assert_eq!(untold.detail(), "the platform tells a time no clock holds");
}

#[test]
fn a_number_is_counted_in_another_type_only_where_it_fits() {
    assert_eq!(whole::<i64, i64>(-7), Some(-7));
    assert_eq!(whole::<u64, u32>(7), Some(7));
    assert_eq!(whole::<u64, u32>(u64::MAX), None);
    assert_eq!(whole::<i64, u32>(-1), None);
}

#[test]
fn a_directory_is_listed_by_name_with_what_stands_at_each_and_nothing_followed() {
    let (_dir, root, elsewhere) = project("list");
    std::fs::write(root.join("b.txt"), "b").unwrap();
    std::fs::write(root.join(".hidden.1.2.writing"), "part").unwrap();
    symlink(&elsewhere, root.join("linked")).unwrap();
    symlink(elsewhere.join("kept.json"), root.join("a-pointer")).unwrap();
    pipe(&root.join("pipe"));
    let files = Directory::new(&root);

    let listed = files.list_blocking(Place::Root, 6).unwrap().unwrap();

    assert_eq!(
        shown(&listed),
        [
            (".hidden.1.2.writing", EntryKind::File),
            ("a-pointer", EntryKind::Other),
            ("b.txt", EntryKind::File),
            ("config", EntryKind::Directory),
            ("linked", EntryKind::Other),
            ("pipe", EntryKind::Other),
        ]
    );
    let config = below("config");
    let inside = files
        .list_blocking(Place::Below(&config), 1)
        .unwrap()
        .unwrap();
    assert_eq!(shown(&inside), [("kept.json", EntryKind::File)]);
    assert!(untouched(&elsewhere));
}

#[test]
fn a_listing_takes_at_most_its_bound() {
    let dir = scratch("list-bound");
    let files = Directory::new(dir.path());
    for name in ["a", "b", "c"] {
        std::fs::write(dir.path().join(name), name).unwrap();
    }
    assert_eq!(
        files.list_blocking(Place::Root, 4).unwrap().unwrap().len(),
        3
    );
    assert_eq!(
        files.list_blocking(Place::Root, 3).unwrap().unwrap().len(),
        3
    );
    let over = files.list_blocking(Place::Root, 2).unwrap_err();
    assert_eq!(over, FilesError::too_many(Place::Root, 2));
    assert_eq!(
        reason(files.list_blocking(Place::Root, 0)),
        FilesErrorKind::TooLarge
    );

    files
        .make_directory_blocking(&below("empty"), Kept::OWNER)
        .unwrap();
    let empty = below("empty");
    assert_eq!(
        files.list_blocking(Place::Below(&empty), 0),
        Ok(Some(vec![]))
    );
}

#[test]
fn what_is_no_directory_is_not_listed() {
    let (_dir, root, elsewhere) = project("list-refused");
    symlink(&elsewhere, root.join("linked")).unwrap();
    let files = Directory::new(&root);
    for (at, why) in [
        ("config/absent", None),
        ("nowhere/absent", None),
        ("config/kept.json", Some(FilesErrorKind::Escaped)),
        ("linked", Some(FilesErrorKind::Escaped)),
        ("linked/deeper", Some(FilesErrorKind::Escaped)),
    ] {
        let at = below(at);
        let listed = files.list_blocking(Place::Below(&at), 8);
        match why {
            None => assert_eq!(listed, Ok(None), "{at}"),
            Some(why) => {
                let refused = listed.unwrap_err();
                assert_eq!((refused.reason(), refused.path()), (why, at.as_str()));
            }
        }
    }
    assert_eq!(
        Directory::new(root.join("absent")).list_blocking(Place::Root, 8),
        Ok(None)
    );
    let file_root = Directory::new(root.join("config/kept.json")).list_blocking(Place::Root, 8);
    let refused = file_root.unwrap_err();
    assert_eq!(
        (refused.reason(), refused.path()),
        (FilesErrorKind::Escaped, ".")
    );
}

#[test]
fn a_name_that_is_no_text_refuses_the_listing() {
    let dir = scratch("list-no-text");
    let unnamed = dir.path().join(OsStr::from_bytes(b"caf\xe9"));
    // A file system that takes only text has no such name to list.
    if std::fs::write(unnamed, "x").is_err() {
        return;
    }
    let refused = Directory::new(dir.path())
        .list_blocking(Place::Root, 8)
        .unwrap_err();
    assert_eq!(refused.reason(), FilesErrorKind::Refused);
    assert_eq!(refused.detail(), "a name in it is no text");
    crate::tests::other_names_are_listed(dir.path(), |files, most| {
        files.list_blocking(Place::Root, most)
    });
}

#[test]
fn a_directory_swapped_for_a_link_after_it_was_reached_lists_what_was_reached() {
    let (dir, root, elsewhere) = project("list-race");
    let aside = dir.path().join("aside");
    let swap = || {
        std::fs::rename(root.join("config"), &aside).unwrap();
        symlink(&elsewhere, root.join("config")).unwrap();
    };
    let config = below("config");
    let listed = list(&Directory::new(&root), Place::Below(&config), 8, &swap)
        .unwrap()
        .unwrap();
    assert_eq!(shown(&listed), [("kept.json", EntryKind::File)]);
}

#[test]
fn a_name_taken_away_since_it_was_read_is_not_listed_and_a_refused_look_is_said() {
    let (_dir, root, _elsewhere) = project("list-vanished");
    let opening = OFlags::DIRECTORY | OFlags::RDONLY | OFlags::CLOEXEC;
    let here = openat(CWD, root.join("config"), opening, Mode::empty()).unwrap();
    let names = vec![c"gone".to_owned(), c"kept.json".to_owned()];
    let entries = entered(&here, Place::Root, names).unwrap();
    assert_eq!(shown(&entries), [("kept.json", EntryKind::File)]);

    let refused = entered(&here, Place::Root, vec![CString::new(too_long()).unwrap()]).unwrap_err();
    assert_eq!(
        (refused.reason(), refused.path()),
        (FilesErrorKind::Refused, ".")
    );
}

#[test]
fn a_time_before_now_is_told_of_a_file_just_written() {
    let dir = scratch("modified-now");
    let files = Directory::new(dir.path());
    files
        .write_blocking(&below("kept"), b"x", Kept::OWNER)
        .unwrap();
    let told = files.modified_blocking(&below("kept")).unwrap().unwrap();
    let age = SystemTime::now().duration_since(told).unwrap_or_default();
    assert!(age < Duration::from_hours(1), "{age:?}");
}
