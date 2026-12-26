use std::fs;
use std::time::Duration;

use super::*;
use crate::tests::{below, names, scratch};

#[test]
fn a_hidden_name_is_told_from_one_a_person_gives() {
    for hidden in [".a.1.2.writing", ".a.txt.10.0.writing", "..x.1.2.writing"] {
        assert!(is_hidden(hidden), "{hidden}");
    }
    assert!(is_hidden(&crate::staging("photo.png")));
    for named in [
        "a.1.2.writing",
        ".a.1.2.written",
        ".a.1.writing",
        "..1.2.writing",
        ".a.b.2.writing",
        ".a.1.b.writing",
        ".a..2.writing",
        ".a.1..writing",
        ".writing",
    ] {
        assert!(!is_hidden(named), "{named}");
    }
}

#[test]
fn a_file_being_written_stands_under_a_hidden_name_beside_its_place() {
    let made = scratch("staged");
    let files = Directory::new(made.path());
    let mut staged = files.stage_blocking(&below("a"), Kept::PRIVATE).unwrap();
    staged.add_blocking(b"half").unwrap();
    let hidden = names(made.path());
    assert_eq!(hidden.len(), 1);
    assert!(is_hidden(&hidden[0]), "{hidden:?}");
    assert_eq!(fs::read(made.path().join(&hidden[0])).unwrap(), b"half");
    assert_eq!(staged.path(), &below("a"));
    let shown = format!("{staged:?}");
    assert!(shown.starts_with("StagedFile { path: "), "{shown}");
    assert!(shown.ends_with(", open: true }"), "{shown}");
    staged.land_blocking().unwrap();
    assert_eq!(names(made.path()), ["a"]);
    assert_eq!(fs::read(made.path().join("a")).unwrap(), b"half");
}

#[test]
fn a_file_given_up_on_leaves_nothing_however_it_was() {
    let made = scratch("given-up");
    let files = Directory::new(made.path());
    let stage = || files.stage_blocking(&below("a"), Kept::PRIVATE).unwrap();
    drop(stage());
    assert_eq!(names(made.path()), Vec::<String>::new());
    stage().abandon_blocking().unwrap();
    assert_eq!(names(made.path()), Vec::<String>::new());
    // One whose name was taken for a directory's as it was written.
    let mut staged = stage();
    fs::create_dir(made.path().join("a")).unwrap();
    let refused = staged.land_blocking().unwrap_err();
    assert_eq!(refused.path(), "a");
    assert_eq!(names(made.path()), ["a"]);
}

#[test]
fn what_a_crash_left_is_swept_by_its_age_and_nothing_else_is() {
    let made = scratch("swept");
    let files = Directory::new(made.path());
    fs::create_dir(made.path().join("deep")).unwrap();
    for left in [
        ".a.1.2.writing",
        ".b.1.3.writing",
        "deep/.c.1.4.writing",
        "kept",
    ] {
        fs::write(made.path().join(left), b"half").unwrap();
    }
    let now = SystemTime::now();
    let earlier = now.checked_sub(Duration::from_hours(1)).unwrap();
    let later = now.checked_add(Duration::from_hours(1)).unwrap();
    assert_eq!(files.sweep_blocking(earlier, 9), Ok(0));
    assert_eq!(files.sweep_blocking(later, 2), Ok(2));
    assert_eq!(files.sweep_blocking(later, 2), Ok(1));
    assert_eq!(files.sweep_blocking(later, 2), Ok(0));
    assert_eq!(names(made.path()), ["deep", "kept"]);
}

#[test]
fn a_file_written_at_the_very_moment_a_sweep_begins_from_is_kept() {
    let made = scratch("swept-at");
    let files = Directory::new(made.path());
    fs::write(made.path().join(".a.1.2.writing"), b"half").unwrap();
    let at = files.modified_blocking(&below(".a.1.2.writing"));
    assert_eq!(files.sweep_blocking(at.unwrap().unwrap(), 9), Ok(0));
}

// Windows keeps the name of a file taken away while it is open.
#[cfg(unix)]
#[test]
fn a_file_somebody_else_took_away_is_given_up_on_and_one_that_cannot_be_is_told() {
    let made = scratch("taken-away");
    let files = Directory::new(made.path());
    let stage = || files.stage_blocking(&below("a"), Kept::PRIVATE).unwrap();
    let mut gone = stage();
    fs::remove_file(made.path().join(&names(made.path())[0])).unwrap();
    assert_eq!(gone.abandon_blocking(), Ok(()));
    let mut stuck = stage();
    let hidden = made.path().join(&names(made.path())[0]);
    fs::remove_file(&hidden).unwrap();
    fs::create_dir(&hidden).unwrap();
    assert_eq!(stuck.abandon_blocking().unwrap_err().path(), "a");
}
