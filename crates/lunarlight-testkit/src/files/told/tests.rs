use lunarlight_files::{Files, FilesErrorKind};

use super::*;
use crate::testing::finished;

fn below(path: &str) -> Below {
    Below::new(path).unwrap()
}

/// Files that hold `a` at `a` and `b` at `b`.
fn two() -> (FakeFiles, Below, Below) {
    let files = FakeFiles::new();
    let (a, b) = (below("a"), below("b"));
    files.hold_file(&a, b"a", Kept::OWNER).unwrap();
    files.hold_file(&b, b"b", Kept::SHARED).unwrap();
    (files, a, b)
}

fn read(files: &FakeFiles, path: &Below) -> Result<Option<Vec<u8>>, FilesError> {
    finished(files.read(path, 9))
}

fn write(files: &FakeFiles, path: &Below) -> Result<(), FilesError> {
    finished(files.write(path, b"new".to_vec(), Kept::OWNER))
}

fn full(path: &Below) -> FilesError {
    FilesError::new(FilesErrorKind::Refused, path, "No space left on device")
}

#[test]
fn the_reads_of_one_path_fail_once_or_always_and_no_other_call_does() {
    let (files, a, b) = two();
    files.fail_reads(&a, Fails::Once, full(&a));
    assert_eq!(read(&files, &b), Ok(Some(b"b".to_vec())));
    assert_eq!(finished(files.exists(&a)), Ok(true));
    assert_eq!(read(&files, &a), Err(full(&a)));
    assert_eq!(read(&files, &a), Ok(Some(b"a".to_vec())));

    files.fail_reads(&a, Fails::Always, full(&a));
    for _ in 0..3 {
        assert_eq!(read(&files, &a), Err(full(&a)));
    }
    assert_eq!(write(&files, &a), Ok(()));
    assert_eq!(files.reads(&a), 5);
    files.mend();
    assert_eq!(read(&files, &a), Ok(Some(b"new".to_vec())));
}

#[test]
fn the_writes_of_one_path_fail_and_change_nothing() {
    let (files, a, b) = two();
    files.fail_writes(&a, Fails::Once, full(&a));
    assert_eq!(read(&files, &a), Ok(Some(b"a".to_vec())));
    assert_eq!(write(&files, &b), Ok(()));
    assert_eq!(write(&files, &a), Err(full(&a)));
    assert_eq!(read(&files, &a), Ok(Some(b"a".to_vec())));
    assert_eq!(write(&files, &a), Ok(()));

    let made = below("made");
    files.fail_writes(&made, Fails::Always, full(&made));
    for _ in 0..2 {
        let create = files.create(&made, vec![], Kept::OWNER);
        assert_eq!(finished(create), Err(full(&made)));
    }
    assert_eq!(files.paths(), ["a", "b"]);
}

#[test]
fn every_write_fails_until_it_is_mended_and_what_is_there_stays_in_reach() {
    let (files, a, b) = two();
    files.fail_every_write(full(&a));
    for path in [&a, &b, &a] {
        assert_eq!(write(&files, path), Err(full(&a)));
    }
    let [made, moved, directory] = ["c", "moved", "d"].map(below);
    let create = files.create(&made, vec![], Kept::OWNER);
    assert_eq!(finished(create), Err(full(&a)));
    assert_eq!(read(&files, &a), Ok(Some(b"a".to_vec())));
    let renamed = files.rename(&a, &moved, Kept::OWNER);
    assert_eq!(finished(renamed), Ok(true));
    assert_eq!(finished(files.remove(&b)), Ok(true));
    let directory = files.make_directory(&directory, Kept::OWNER);
    assert_eq!(finished(directory), Ok(true));

    files.fail_next(full(&b));
    files.mend();
    assert_eq!(write(&files, &a), Ok(()));
}

#[test]
fn what_is_told_first_fails_first_and_the_next_call_before_either() {
    let (files, a, b) = two();
    let linked = FilesError::new(FilesErrorKind::Escaped, &a, "");
    files.fail_reads(&a, Fails::Once, full(&a));
    files.fail_reads(&a, Fails::Always, linked.clone());
    files.fail_next(full(&b));
    let said: Vec<_> = (0..4).map(|_| read(&files, &a).unwrap_err()).collect();
    assert_eq!(said, [full(&b), full(&a), linked.clone(), linked]);
}

#[test]
fn another_writer_comes_between_a_read_and_the_write_after_it() {
    let (files, a, b) = two();
    for contents in [b"1", b"2"] {
        files.after_read(&a, move |files| {
            files
                .hold_file(&below("a"), contents, Kept::SHARED)
                .unwrap();
        });
    }
    // Neither another path, nor another call, nor a read nobody waits for.
    assert_eq!(read(&files, &b), Ok(Some(b"b".to_vec())));
    assert_eq!(finished(files.exists(&a)), Ok(true));
    drop(files.read(&a, 9));
    assert_eq!(files.kept(&a), Some(Kept::OWNER));

    // The read is answered what stood there before the other wrote.
    assert_eq!(read(&files, &a), Ok(Some(b"a".to_vec())));
    assert_eq!(files.kept(&a), Some(Kept::SHARED));
    assert_eq!(read(&files, &a), Ok(Some(b"1".to_vec())));
    assert_eq!(read(&files, &a), Ok(Some(b"2".to_vec())));
    assert_eq!(read(&files, &a), Ok(Some(b"2".to_vec())));
    // What the other did is not counted as a call of the port's.
    assert_eq!((files.reads(&a), files.writes(&a)), (4, 0));
}

#[test]
fn another_writer_follows_a_read_that_fails_and_may_read_itself() {
    let (files, a, _) = two();
    files.fail_reads(&a, Fails::Once, full(&a));
    files.fail_every_write(full(&a));
    files.after_read(&a, |files| {
        let a = below("a");
        assert_eq!(read(files, &a), Ok(Some(b"a".to_vec())));
        assert_eq!(files.take_away(&a), Ok(true));
        assert_eq!(files.take_away(&a), Ok(false));
        files.hold_file(&below("theirs"), b"", Kept::OWNER).unwrap();
    });
    assert_eq!(read(&files, &a), Err(full(&a)));
    assert_eq!(read(&files, &a), Ok(None));
    assert_eq!(files.paths(), ["b", "theirs"]);
    assert_eq!(files.removals(&a), 0);
}

#[test]
fn a_clone_is_the_same_files() {
    let (files, a, _) = two();
    let other = files.clone();
    other.fail_writes(&a, Fails::Once, full(&a));
    other.after_read(&a, |files| {
        assert_eq!(files.take_away(&below("a")), Ok(true));
    });
    assert_eq!(write(&files, &a), Err(full(&a)));
    assert_eq!(read(&files, &a), Ok(Some(b"a".to_vec())));
    assert_eq!(read(&other, &a), Ok(None));
    assert_eq!(other.reads(&a), 2);
}

#[test]
fn a_file_takes_its_name_empty_first_where_that_is_told_and_another_may_come_between() {
    let (files, a, _) = two();
    let made = below("made");
    let create = |kept| finished(files.create(&made, b"whole".to_vec(), kept));
    let whole = Kept::OWNER.named_whole(true);
    files.after_name_taken(&made, |_| panic!("no name is taken empty"));
    assert_eq!(create(whole), Ok(true));
    let (files, _, _) = two();
    files.name_empty_first();
    let create = |path: &Below, kept| finished(files.create(path, b"whole".to_vec(), kept));
    let refused = create(&made, whole).unwrap_err();
    assert_eq!(refused.reason(), FilesErrorKind::Unsupported);
    assert_eq!(files.paths(), ["a", "b"]);

    assert_eq!(create(&a, Kept::OWNER), Ok(false));
    assert_eq!(create(&made, Kept::OWNER), Ok(true));
    assert_eq!(read(&files, &made), Ok(Some(b"whole".to_vec())));

    let seen = below("seen");
    files.after_name_taken(&seen, |files| {
        assert_eq!(read(files, &below("seen")), Ok(Some(Vec::new())));
        files.take_away(&below("seen")).unwrap();
    });
    assert_eq!(create(&seen, Kept::OWNER), Ok(true));
    assert_eq!(read(&files, &seen), Ok(Some(b"whole".to_vec())));
    let theirs = below("theirs");
    files.after_name_taken(&theirs, |files| {
        let held = files.hold_file(&below("theirs"), b"theirs", Kept::OWNER);
        held.unwrap();
    });
    assert_eq!(create(&theirs, Kept::OWNER), Ok(false));
    assert_eq!(read(&files, &theirs), Ok(Some(b"theirs".to_vec())));
}
