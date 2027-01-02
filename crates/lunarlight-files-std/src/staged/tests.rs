use std::fs;
use std::time::Duration;

use lunarlight_testkit::answered;

use super::*;
use crate::tests::{below, names, scratch};

#[test]
fn a_file_being_written_stands_under_a_hidden_name_beside_its_place() {
    let made = scratch("staged");
    let files = Directory::new(made.path());
    let mut staged = files.stage_blocking(&below("a"), Kept::PRIVATE).unwrap();
    staged.add_blocking(b"half").unwrap();
    let hidden = names(made.path());
    assert_eq!(hidden.len(), 1);
    assert_eq!(writer_of(&hidden[0]), Some("_"), "{hidden:?}");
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
fn a_piece_that_cannot_be_written_gives_the_file_up() {
    let made = scratch("unwritten");
    let files = Directory::new(made.path());
    let mut staged = files.stage_blocking(&below("a"), Kept::PRIVATE).unwrap();
    let hidden = made.path().join(&names(made.path())[0]);
    // Opened to be read alone, so that the platform refuses to write to it.
    staged.stage.as_mut().unwrap().file = fs::File::open(hidden).unwrap();
    let refused = staged.add_blocking(b"half").unwrap_err();
    assert_eq!(
        (refused.path(), refused.reason()),
        ("a", FilesErrorKind::Refused)
    );
    assert_eq!(names(made.path()), Vec::<String>::new());
    let spent = staged.add_blocking(b"half").unwrap_err();
    assert_eq!(spent.detail(), "the file is no longer being written");
    assert_ne!(refused.detail(), spent.detail());
}

#[test]
fn the_port_sweeps_as_the_blocking_call_does() {
    let made = scratch("swept-by-the-port");
    let files = Directory::new(made.path()).sweeping_every_writer();
    for left in [".a._.1.2.writing", ".b._.1.3.writing"] {
        fs::write(made.path().join(left), b"half").unwrap();
    }
    let now = SystemTime::now();
    let earlier = now.checked_sub(Duration::from_hours(1)).unwrap();
    let later = now.checked_add(Duration::from_hours(1)).unwrap();
    let sweep = |before, most| answered(StagedFiles::sweep(&files, before, most)).unwrap();
    assert_eq!(sweep(earlier, 9), Ok(0));
    assert_eq!(sweep(later, 1), Ok(1));
    assert_eq!(names(made.path()).len(), 1);
}

#[test]
fn a_root_that_is_not_there_has_nothing_to_sweep() {
    let made = scratch("swept-nowhere");
    let files = Directory::new(made.path().join("never-made")).sweeping_every_writer();
    assert_eq!(files.sweep_blocking(SystemTime::now(), 9), Ok(0));
}

#[test]
fn what_a_crash_left_is_swept_by_its_age_and_nothing_else_is() {
    let made = scratch("swept");
    let files = Directory::new(made.path()).writing_as("notes").unwrap();
    fs::create_dir(made.path().join("deep")).unwrap();
    for left in [
        ".a.notes.1.2.writing",
        ".b.notes.1.3.writing",
        "deep/.c.notes.1.4.writing",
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
fn a_sweep_leaves_what_another_writer_left_unless_it_is_asked_for_every_one() {
    let made = scratch("swept-writers");
    let left = [
        // One another program hides by a rule of its own.
        ".a.1.2.writing",
        ".a._.1.2.writing",
        ".a.notes.1.2.writing",
        ".a.other.1.2.writing",
    ];
    for left in left {
        fs::write(made.path().join(left), b"half").unwrap();
    }
    let later = SystemTime::now()
        .checked_add(Duration::from_hours(1))
        .unwrap();
    let files = Directory::new(made.path());
    let refused = files.sweep_blocking(later, 9).unwrap_err();
    assert_eq!(refused.reason(), FilesErrorKind::Unsupported);
    assert_eq!(names(made.path()), left);
    let ours = files.clone().writing_as("notes").unwrap();
    assert_eq!(ours.sweep_blocking(later, 9), Ok(1));
    assert_eq!(names(made.path()), [left[0], left[1], left[3]]);
    assert_eq!(
        files.sweeping_every_writer().sweep_blocking(later, 9),
        Ok(2)
    );
    assert_eq!(names(made.path()), [left[0]]);
}

#[test]
fn a_file_swept_and_not_flushed_was_swept_and_one_that_is_refused_was_not() {
    let refused = |reason| Err(FilesError::new(reason, &below("a"), "an I/O error"));
    assert_eq!(flushed_or_not(Ok(true)), Ok(true));
    assert_eq!(flushed_or_not(Ok(false)), Ok(false));
    assert_eq!(flushed_or_not(refused(FilesErrorKind::Unflushed)), Ok(true));
    let other = refused(FilesErrorKind::Refused);
    assert_eq!(flushed_or_not(other.clone()), other);
}

/// A name no path may have is passed over, with all a directory of it holds.
#[cfg(unix)]
#[test]
fn a_name_that_no_path_reaches_is_not_gone_into() {
    let made = scratch("swept-unnamed");
    let files = Directory::new(made.path()).sweeping_every_writer();
    let unnamed = made.path().join("a\\b");
    fs::create_dir(&unnamed).unwrap();
    for at in [&unnamed, made.path()] {
        fs::write(at.join(".a._.1.2.writing"), b"half").unwrap();
    }
    let later = SystemTime::now() + Duration::from_hours(1);
    assert_eq!(files.sweep_blocking(later, 9), Ok(1));
    assert_eq!(names(&unnamed), [".a._.1.2.writing"]);
}

#[test]
fn a_tree_deeper_than_any_a_program_keeps_is_refused_and_not_gone_through() {
    let made = scratch("swept-deep");
    let files = Directory::new(made.path()).sweeping_every_writer();
    let later = SystemTime::now() + Duration::from_hours(1);
    let deep = |levels: usize| made.path().join(vec!["d"; levels].join("/"));
    fs::create_dir_all(deep(MOST_DEPTH)).unwrap();
    assert_eq!(files.sweep_blocking(later, 9), Ok(0));
    fs::create_dir(deep(MOST_DEPTH + 1)).unwrap();
    let refused = files.sweep_blocking(later, 9).unwrap_err();
    assert_eq!(refused.reason(), FilesErrorKind::TooDeep);
}

#[test]
fn a_file_written_at_the_very_moment_a_sweep_begins_from_is_kept() {
    let made = scratch("swept-at");
    let files = Directory::new(made.path()).sweeping_every_writer();
    fs::write(made.path().join(".a._.1.2.writing"), b"half").unwrap();
    let at = files.modified_blocking(&below(".a._.1.2.writing"));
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
