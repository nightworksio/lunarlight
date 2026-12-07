use super::*;
use crate::testing::finished;

fn below(path: &str) -> Below {
    Below::new(path).unwrap()
}

fn reason<T: std::fmt::Debug>(answer: Result<T, FilesError>) -> FilesErrorKind {
    answer.unwrap_err().reason()
}

#[test]
fn a_file_is_kept_as_it_was_written_and_its_directories_as_they_were_made() {
    let files = FakeFiles::new();
    let at = below("state/sessions/kept.json");
    let kept = Kept::SHARED.with_directory_mode(0o750);
    finished(files.write(&at, b"kept".to_vec(), kept)).unwrap();
    assert_eq!(finished(files.read(&at, 4)), Ok(Some(b"kept".to_vec())));
    assert_eq!(files.kept(&at), Some(kept));
    assert_eq!(files.directory_mode(&below("state")), Some(0o750));
    assert_eq!(files.directory_mode(&below("state/sessions")), Some(0o750));
    assert_eq!(files.directory_mode(&at), None);
    assert_eq!(files.kept(&below("state/sessions")), None);
    assert_eq!(files.paths(), ["state/sessions/kept.json"]);

    // A directory made already keeps the mode it was made with.
    let beside = below("state/other.json");
    finished(files.write(&beside, vec![], Kept::OWNER)).unwrap();
    assert_eq!(files.directory_mode(&below("state")), Some(0o750));
    assert_eq!(files.kept(&beside), Some(Kept::OWNER));
    assert_eq!(
        files.paths(),
        ["state/other.json", "state/sessions/kept.json"]
    );
}

#[test]
fn a_read_past_its_bound_hands_back_nothing() {
    let files = FakeFiles::new();
    let at = below("kept");
    finished(files.write(&at, b"four".to_vec(), Kept::OWNER)).unwrap();
    let error = finished(files.read(&at, 3)).unwrap_err();
    assert_eq!(error, FilesError::too_large(&at, 3));
    assert_eq!(finished(files.read(&at, 4)), Ok(Some(b"four".to_vec())));
}

#[test]
fn a_write_that_makes_no_directory_goes_only_where_one_is() {
    let files = FakeFiles::new();
    let at = below("made/by/hand/kept");
    let unmade = Kept::OWNER.making(false);
    assert_eq!(
        reason(finished(files.write(&at, b"x".to_vec(), unmade))),
        FilesErrorKind::Absent
    );
    assert_eq!(files.directory_mode(&below("made")), None);
    assert_eq!(files.paths(), Vec::<String>::new());

    files.make_directory(&below("made/by/hand"), 0o711).unwrap();
    assert_eq!(files.directory_mode(&below("made")), Some(0o711));
    finished(files.write(&at, b"x".to_vec(), unmade)).unwrap();
    assert_eq!(finished(files.read(&at, 1)), Ok(Some(b"x".to_vec())));

    // One made already keeps its mode.
    files.make_directory(&below("made/by"), 0o700).unwrap();
    assert_eq!(files.directory_mode(&below("made/by")), Some(0o711));
}

#[test]
fn no_directory_is_made_where_a_file_stands() {
    let files = FakeFiles::new();
    finished(files.write(&below("a/file"), vec![], Kept::OWNER)).unwrap();
    for path in ["a/file", "a/file/below"] {
        let error = files.make_directory(&below(path), 0o700).unwrap_err();
        assert_eq!(error.reason(), FilesErrorKind::Escaped);
        assert_eq!(error.path(), path);
    }
    assert_eq!(files.directory_mode(&below("a/file")), None);
}

#[test]
fn a_file_is_no_directory_and_a_directory_is_no_file() {
    let files = FakeFiles::new();
    finished(files.write(&below("a/file"), b"kept".to_vec(), Kept::OWNER)).unwrap();
    let through = below("a/file/below");
    assert_eq!(
        reason(finished(files.read(&through, 9))),
        FilesErrorKind::Escaped
    );
    assert_eq!(
        reason(finished(files.write(&through, vec![], Kept::OWNER))),
        FilesErrorKind::Escaped
    );
    assert_eq!(
        reason(finished(files.remove(&through))),
        FilesErrorKind::Escaped
    );

    let directory = below("a");
    assert_eq!(
        reason(finished(files.read(&directory, 9))),
        FilesErrorKind::Escaped
    );
    assert_eq!(
        reason(finished(files.write(&directory, vec![], Kept::OWNER))),
        FilesErrorKind::Refused
    );
    assert_eq!(
        reason(finished(files.remove(&directory))),
        FilesErrorKind::Refused
    );
    assert_eq!(
        finished(files.read(&below("a/file"), 9)),
        Ok(Some(b"kept".to_vec()))
    );
    assert_eq!(files.paths(), ["a/file"]);
}

#[test]
fn what_is_not_there_is_read_and_removed_as_nothing() {
    let files = FakeFiles::new();
    for path in ["absent", "nowhere/absent"] {
        assert_eq!(finished(files.read(&below(path), 9)), Ok(None));
        assert_eq!(finished(files.remove(&below(path))), Ok(false));
    }
    let at = below("state/kept");
    finished(files.write(&at, vec![], Kept::OWNER)).unwrap();
    assert_eq!(finished(files.remove(&at)), Ok(true));
    assert_eq!(finished(files.remove(&at)), Ok(false));
    assert_eq!(finished(files.read(&at, 9)), Ok(None));
    // Its directory stays, as on a disk.
    assert_eq!(files.directory_mode(&below("state")), Some(0o700));
}

#[test]
fn a_call_that_is_told_to_fail_does_nothing_and_the_next_is_answered() {
    let files = FakeFiles::new();
    let at = below("kept");
    let full = FilesError::new(FilesErrorKind::Refused, &at, "No space left on device");
    files.fail_next(full.clone());
    assert_eq!(
        finished(files.write(&at, b"x".to_vec(), Kept::OWNER)),
        Err(full)
    );
    assert_eq!(files.paths(), Vec::<String>::new());
    finished(files.write(&at, b"x".to_vec(), Kept::OWNER)).unwrap();

    let linked = FilesError::new(FilesErrorKind::Escaped, &at, "");
    files.fail_next(linked.clone());
    assert_eq!(finished(files.read(&at, 1)), Err(linked));
    let theirs = FilesError::new(FilesErrorKind::NotOwned, &at, "");
    files.fail_next(theirs.clone());
    assert_eq!(finished(files.remove(&at)), Err(theirs));
    assert_eq!(finished(files.read(&at, 1)), Ok(Some(b"x".to_vec())));
}

#[test]
fn a_write_nobody_waits_for_is_not_made() {
    let files = FakeFiles::new();
    drop(files.write(&below("kept"), b"x".to_vec(), Kept::OWNER));
    assert_eq!(files.paths(), Vec::<String>::new());
    assert_eq!(files.writes(&below("kept")), 0);
}

#[test]
fn each_call_waited_for_is_counted_by_its_path_whatever_it_answered() {
    let files = FakeFiles::new();
    let at = below("state/kept.json");
    let beside = below("state/other.json");
    assert_eq!(
        (files.reads(&at), files.writes(&at), files.removals(&at)),
        (0, 0, 0)
    );

    // Calls answered nothing, refused and failed count as the rest do.
    assert_eq!(finished(files.read(&at, 9)), Ok(None));
    assert_eq!(
        reason(finished(files.write(
            &at,
            b"x".to_vec(),
            Kept::OWNER.making(false)
        ))),
        FilesErrorKind::Absent
    );
    files.fail_next(FilesError::new(FilesErrorKind::Refused, &at, ""));
    assert!(finished(files.write(&at, b"x".to_vec(), Kept::OWNER)).is_err());
    finished(files.write(&at, b"x".to_vec(), Kept::OWNER)).unwrap();
    assert_eq!(finished(files.read(&at, 9)), Ok(Some(b"x".to_vec())));
    assert_eq!(finished(files.remove(&at)), Ok(true));
    assert_eq!(finished(files.remove(&at)), Ok(false));
    assert_eq!(
        (files.reads(&at), files.writes(&at), files.removals(&at)),
        (2, 3, 2)
    );

    // Each path is counted on its own, and a directory is a path too.
    finished(files.write(&beside, b"y".to_vec(), Kept::OWNER)).unwrap();
    assert_eq!(
        (
            files.reads(&beside),
            files.writes(&beside),
            files.removals(&beside)
        ),
        (0, 1, 0)
    );
    assert_eq!(
        reason(finished(files.read(&below("state"), 9))),
        FilesErrorKind::Escaped
    );
    assert_eq!(files.reads(&below("state")), 1);
    assert_eq!(files.writes(&at), 3);
}

#[test]
fn neither_a_path_nor_what_it_holds_is_shown() {
    let files = FakeFiles::new();
    finished(files.write(&below("tok-4f9a"), b"hunter2".to_vec(), Kept::OWNER)).unwrap();
    assert_eq!(format!("{files:?}"), "FakeFiles(..)");
}
