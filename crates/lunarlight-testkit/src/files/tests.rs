use super::*;
use crate::conformance::{opened_conformance, staged_conformance};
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

    files.hold_directory(&below("made/by/hand"), 0o711).unwrap();
    assert_eq!(files.directory_mode(&below("made")), Some(0o711));
    finished(files.write(&at, b"x".to_vec(), unmade)).unwrap();
    assert_eq!(finished(files.read(&at, 1)), Ok(Some(b"x".to_vec())));

    // One made already keeps its mode.
    files.hold_directory(&below("made/by"), 0o700).unwrap();
    assert_eq!(files.directory_mode(&below("made/by")), Some(0o711));
}

#[test]
fn no_directory_is_made_where_a_file_stands() {
    let files = FakeFiles::new();
    finished(files.write(&below("a/file"), vec![], Kept::OWNER)).unwrap();
    for path in ["a/file", "a/file/below"] {
        let error = files.hold_directory(&below(path), 0o700).unwrap_err();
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

fn at(seconds: u64) -> Option<SystemTime> {
    UNIX_EPOCH.checked_add(Duration::from_secs(seconds))
}

fn shown(listed: Option<Vec<Entry>>) -> Option<Vec<(String, EntryKind)>> {
    let shown = |entry: &Entry| (entry.name().to_owned(), entry.kind());
    listed.map(|listed| listed.iter().map(shown).collect())
}

#[test]
fn a_file_is_made_only_where_nothing_stands_and_its_way_as_it_is_kept() {
    let files = FakeFiles::new();
    let at = below("state/kept");
    let kept = Kept::SHARED.with_directory_mode(0o750);
    let create = |path: &str, kept| finished(files.create(&below(path), b"new".to_vec(), kept));
    assert_eq!(
        finished(files.create(&at, b"first".to_vec(), kept)),
        Ok(true)
    );
    assert_eq!(files.directory_mode(&below("state")), Some(0o750));
    assert_eq!(create("state/kept", Kept::OWNER), Ok(false));
    assert_eq!(finished(files.read(&at, 9)), Ok(Some(b"first".to_vec())));
    assert_eq!(files.kept(&at), Some(kept));

    // A directory stands at its name as a file does, and a file is no way.
    assert_eq!(create("state", Kept::OWNER), Ok(false));
    assert_eq!(
        reason(create("state/kept/below", Kept::OWNER)),
        FilesErrorKind::Escaped
    );
    let unmade = Kept::OWNER.making(false);
    assert_eq!(reason(create("never/kept", unmade)), FilesErrorKind::Absent);
    assert_eq!(files.directory_mode(&below("never")), None);
    assert_eq!(files.paths(), ["state/kept"]);
    assert_eq!(create("state/other", unmade), Ok(true));
    assert_eq!(files.paths(), ["state/kept", "state/other"]);
}

#[test]
fn time_is_told_by_what_was_changed_and_kept_by_what_is_moved() {
    let files = FakeFiles::new();
    let modified = |path: &str| finished(files.modified(&below(path)));
    let (first, second) = (below("a/first"), below("a/second"));
    finished(files.write(&first, vec![], Kept::OWNER)).unwrap();
    finished(files.create(&second, vec![], Kept::OWNER)).unwrap();
    assert_eq!(modified("a"), Ok(at(1)));
    assert_eq!(modified("a/first"), Ok(at(2)));
    assert_eq!(modified("a/second"), Ok(at(3)));

    // A file written again was changed again, and one not made is as it was.
    finished(files.write(&first, vec![], Kept::OWNER)).unwrap();
    assert_eq!(modified("a/first"), Ok(at(4)));
    assert_eq!(
        finished(files.create(&second, vec![], Kept::OWNER)),
        Ok(false)
    );
    assert_eq!(modified("a/second"), Ok(at(3)));

    // Each directory made is a change, and one that stood is as it was.
    let deep = below("b/c");
    assert_eq!(finished(files.make_directory(&deep, Kept::OWNER)), Ok(true));
    assert_eq!((modified("b"), modified("b/c")), (Ok(at(5)), Ok(at(6))));
    assert_eq!(
        finished(files.make_directory(&deep, Kept::OWNER)),
        Ok(false)
    );
    files.hold_directory(&below("b/d"), 0o700).unwrap();
    files.hold_directory(&below("b/d"), 0o700).unwrap();
    assert_eq!((modified("b"), modified("b/d")), (Ok(at(5)), Ok(at(7))));

    let moved = below("b/c/first");
    assert_eq!(
        finished(files.rename(&first, &moved, Kept::OWNER)),
        Ok(true)
    );
    assert_eq!(modified("b/c/first"), Ok(at(4)));
    assert_eq!(
        finished(files.rename(&deep, &below("e"), Kept::OWNER)),
        Ok(true)
    );
    assert_eq!((modified("e"), modified("e/first")), (Ok(at(6)), Ok(at(4))));
    for nothing in ["a/first", "b/c", "absent", "nowhere/absent"] {
        assert_eq!(modified(nothing), Ok(None), "{nothing}");
    }
    assert_eq!(reason(modified("a/second/below")), FilesErrorKind::Escaped);
}

#[test]
fn a_move_takes_a_file_or_a_directory_with_all_below_it_to_a_free_name() {
    let files = FakeFiles::new();
    for (path, contents) in [("a/one", b"1"), ("a/deep/two", b"2"), ("ab/three", b"3")] {
        finished(files.write(&below(path), contents.to_vec(), Kept::SHARED)).unwrap();
    }
    let kept = Kept::OWNER.with_directory_mode(0o750);
    let one = below("made/one");
    assert_eq!(
        finished(files.rename(&below("a/one"), &one, kept)),
        Ok(true)
    );
    assert_eq!(finished(files.read(&one, 1)), Ok(Some(b"1".to_vec())));
    // The way is made as the move says, and what is moved is kept as it was.
    assert_eq!(files.directory_mode(&below("made")), Some(0o750));
    assert_eq!(files.kept(&one), Some(Kept::SHARED));

    // A name that only starts as the directory's does is not below it.
    assert_eq!(
        finished(files.rename(&below("a"), &below("b"), kept)),
        Ok(true)
    );
    assert_eq!(files.paths(), ["ab/three", "b/deep/two", "made/one"]);
    let shared = Kept::SHARED.directory_mode();
    for (directory, mode) in [("b", Some(shared)), ("b/deep", Some(shared)), ("a", None)] {
        assert_eq!(files.directory_mode(&below(directory)), mode, "{directory}");
    }
    assert_eq!(files.directory_mode(&below("a/deep")), None);
    assert_eq!(files.directory_mode(&below("ab")), Some(shared));
}

#[test]
fn nothing_is_moved_over_what_stands_or_from_nowhere_or_below_itself() {
    let files = FakeFiles::new();
    finished(files.write(&below("a/one"), b"1".to_vec(), Kept::OWNER)).unwrap();
    finished(files.write(&below("b/two"), b"2".to_vec(), Kept::OWNER)).unwrap();
    let rename =
        |from: &str, to: &str, kept| finished(files.rename(&below(from), &below(to), kept));
    for (from, to) in [
        ("a/one", "b/two"),
        ("a/one", "b"),
        ("a", "b"),
        ("a/one", "a/one"),
    ] {
        assert_eq!(rename(from, to, Kept::OWNER), Ok(false), "{from} to {to}");
    }
    for (from, to, why) in [
        ("absent", "c", FilesErrorKind::Absent),
        ("nowhere/absent", "c", FilesErrorKind::Absent),
        ("a/one/below", "c", FilesErrorKind::Escaped),
        ("a/one", "b/two/below", FilesErrorKind::Escaped),
        ("a", "a/deeper", FilesErrorKind::Refused),
        ("a", "a/deeper/still", FilesErrorKind::Refused),
    ] {
        assert_eq!(reason(rename(from, to, Kept::OWNER)), why, "{from} to {to}");
    }
    let into = rename("a", "a/deeper", Kept::OWNER).unwrap_err();
    assert_eq!(
        (into.path(), into.detail()),
        ("a", "a directory is not moved into itself")
    );
    let unmade = Kept::OWNER.making(false);
    assert_eq!(
        reason(rename("a/one", "never/one", unmade)),
        FilesErrorKind::Absent
    );
    assert_eq!(files.directory_mode(&below("never")), None);
    assert_eq!(files.directory_mode(&below("c")), None);
    assert_eq!(files.paths(), ["a/one", "b/two"]);
    assert_eq!(
        finished(files.read(&below("b/two"), 1)),
        Ok(Some(b"2".to_vec()))
    );
    assert_eq!(rename("a/one", "b/one", unmade), Ok(true));
}

#[test]
fn what_stands_is_a_file_or_a_directory_and_nothing_is_seen_through_a_file() {
    let files = FakeFiles::new();
    finished(files.write(&below("a/file"), vec![], Kept::OWNER)).unwrap();
    let exists = |path: &str| finished(files.exists(&below(path)));
    for (path, stands) in [
        ("a/file", true),
        ("a", true),
        ("a/absent", false),
        ("nowhere/absent", false),
    ] {
        assert_eq!(exists(path), Ok(stands), "{path}");
    }
    assert_eq!(reason(exists("a/file/below")), FilesErrorKind::Escaped);
}

#[test]
fn a_directory_is_made_once_as_it_is_kept_and_never_where_a_file_stands() {
    let files = FakeFiles::new();
    let kept = Kept::OWNER.with_directory_mode(0o750);
    let make = |path: &str, kept| finished(files.make_directory(&below(path), kept));
    assert_eq!(make("a/b", kept), Ok(true));
    assert_eq!(make("a/b", Kept::SHARED), Ok(false));
    assert_eq!(make("a", Kept::SHARED), Ok(false));
    for directory in ["a", "a/b"] {
        assert_eq!(files.directory_mode(&below(directory)), Some(0o750));
    }

    finished(files.write(&below("a/file"), vec![], Kept::OWNER)).unwrap();
    let over = make("a/file", kept).unwrap_err();
    assert_eq!(
        (over.reason(), over.detail()),
        (
            FilesErrorKind::Escaped,
            "a file stands where the directory would go"
        )
    );
    assert_eq!(reason(make("a/file/below", kept)), FilesErrorKind::Escaped);
    assert_eq!(files.directory_mode(&below("a/file")), None);

    let unmade = kept.making(false);
    assert_eq!(reason(make("never/made", unmade)), FilesErrorKind::Absent);
    assert_eq!(files.directory_mode(&below("never")), None);
    assert_eq!(make("a/c", unmade), Ok(true));
    assert_eq!(files.directory_mode(&below("a/c")), Some(0o750));
}

#[test]
fn a_directory_is_taken_away_only_where_nothing_is_below_it() {
    let files = FakeFiles::new();
    let remove = |path: &str| finished(files.remove_directory(&below(path)));
    finished(files.write(&below("a/file"), vec![], Kept::OWNER)).unwrap();
    finished(files.make_directory(&below("a/b/c"), Kept::OWNER)).unwrap();
    let held = remove("a").unwrap_err();
    assert_eq!(
        (held.reason(), held.detail()),
        (
            FilesErrorKind::Refused,
            "the directory holds something, and only an empty one is taken away"
        )
    );
    // A directory below is something it holds, though that holds nothing.
    assert_eq!(reason(remove("a/b")), FilesErrorKind::Refused);
    let file = remove("a/file").unwrap_err();
    assert_eq!(
        (file.reason(), file.detail()),
        (
            FilesErrorKind::Escaped,
            "a file stands at its name, and is no directory"
        )
    );
    assert_eq!(reason(remove("a/file/below")), FilesErrorKind::Escaped);
    assert_eq!(remove("a/b/c"), Ok(true));
    assert_eq!(files.directory_mode(&below("a/b/c")), None);
    assert_eq!(finished(files.modified(&below("a/b/c"))), Ok(None));
    assert_eq!(remove("a/b/c"), Ok(false));
    assert_eq!(remove("never/there"), Ok(false));
    assert_eq!(remove("a/b"), Ok(true));
    assert_eq!(files.removals(&below("a/b")), 2);
    assert_eq!(files.directory_mode(&below("a")), Some(0o700));
    assert_eq!(files.paths(), ["a/file"]);
}

#[test]
fn a_listing_names_what_a_directory_holds_in_order_within_its_bound() {
    let files = FakeFiles::new();
    for path in [
        "b/z",
        "b/a",
        "b/deep/inside",
        "b/deep/er/inside",
        "other",
        "bb/x",
    ] {
        finished(files.write(&below(path), vec![], Kept::OWNER)).unwrap();
    }
    let b = below("b");
    let (file, directory) = (EntryKind::File, EntryKind::Directory);
    let holding = |pairs: [(&str, EntryKind); 3]| {
        Some(pairs.map(|(name, kind)| (name.to_owned(), kind)).to_vec())
    };
    assert_eq!(
        finished(files.list(Place::Below(&b), 3)).map(shown),
        Ok(holding([("a", file), ("deep", directory), ("z", file)]))
    );
    assert_eq!(
        finished(files.list(Place::Root, 3)).map(shown),
        Ok(holding([
            ("b", directory),
            ("bb", directory),
            ("other", file)
        ]))
    );
    assert_eq!(
        finished(files.list(Place::Below(&b), 2)),
        Err(FilesError::too_many(Place::Below(&b), 2))
    );
    assert_eq!(
        finished(files.list(Place::Root, 2)),
        Err(FilesError::too_many(Place::Root, 2))
    );

    // An empty directory holds nothing, which is within any bound.
    let empty = below("empty");
    finished(files.make_directory(&empty, Kept::OWNER)).unwrap();
    assert_eq!(
        finished(files.list(Place::Below(&empty), 0)),
        Ok(Some(vec![]))
    );
    for nothing in ["absent", "nowhere/absent", "b/absent"] {
        let listed = finished(files.list(Place::Below(&below(nothing)), 9));
        assert_eq!(listed, Ok(None), "{nothing}");
    }
    for no_directory in ["other", "other/below"] {
        let listed = finished(files.list(Place::Below(&below(no_directory)), 9));
        assert_eq!(reason(listed), FilesErrorKind::Escaped, "{no_directory}");
    }
}

#[test]
fn the_calls_beyond_a_read_a_write_and_a_removal_are_counted_too() {
    let files = FakeFiles::new();
    let (at, to, made) = (below("a/kept"), below("a/moved"), below("made"));
    let counted = |path: &Below| {
        (
            files.creates(path),
            files.moves(path),
            files.makes(path),
            files.looks(path),
        )
    };
    assert_eq!(counted(&at), (0, 0, 0, 0));
    finished(files.create(&at, vec![], Kept::OWNER)).unwrap();
    finished(files.create(&at, vec![], Kept::OWNER)).unwrap();
    files.fail_next(FilesError::new(FilesErrorKind::Refused, &at, ""));
    assert!(finished(files.create(&at, vec![], Kept::OWNER)).is_err());
    drop(files.create(&at, vec![], Kept::OWNER));
    assert_eq!(counted(&at), (3, 0, 0, 0));

    // A move is counted at the name it moves from.
    finished(files.rename(&at, &to, Kept::OWNER)).unwrap();
    assert_eq!((counted(&at), counted(&to)), ((3, 1, 0, 0), (0, 0, 0, 0)));
    finished(files.make_directory(&made, Kept::OWNER)).unwrap();
    files.hold_directory(&below("held"), 0o700).unwrap();
    assert_eq!(
        (counted(&made), counted(&below("held"))),
        ((0, 0, 1, 0), (0, 0, 0, 0))
    );

    // Each look is one, whatever it asked, and the root is a place too.
    finished(files.exists(&to)).unwrap();
    finished(files.modified(&to)).unwrap();
    assert!(finished(files.list(Place::Below(&to), 9)).is_err());
    assert_eq!(counted(&to), (0, 0, 0, 3));
    assert_eq!(files.looks(Place::Root), 0);
    for _ in 0..2 {
        finished(files.list(Place::Root, 9)).unwrap();
    }
    assert_eq!(files.looks(Place::Root), 2);
    assert_eq!(
        (files.reads(&to), files.writes(&to), files.removals(&to)),
        (0, 0, 0)
    );
}

#[test]
fn a_call_beyond_those_that_is_told_to_fail_changes_nothing() {
    let files = FakeFiles::new();
    let (at, to) = (below("kept"), below("moved"));
    finished(files.write(&at, b"x".to_vec(), Kept::OWNER)).unwrap();
    let full = FilesError::new(FilesErrorKind::Refused, &at, "No space left on device");
    files.fail_next(full.clone());
    assert_eq!(
        finished(files.rename(&at, &to, Kept::OWNER)),
        Err(full.clone())
    );
    files.fail_next(full.clone());
    assert_eq!(
        finished(files.make_directory(&to, Kept::OWNER)),
        Err(full.clone())
    );
    files.fail_next(full.clone());
    assert_eq!(finished(files.exists(&at)), Err(full.clone()));
    files.fail_next(full.clone());
    assert_eq!(finished(files.modified(&at)), Err(full.clone()));
    files.fail_next(full.clone());
    assert_eq!(finished(files.list(Place::Root, 9)), Err(full));
    assert_eq!(files.paths(), ["kept"]);
    assert_eq!(files.directory_mode(&to), None);
    assert_eq!(finished(files.exists(&at)), Ok(true));
}

/// The paths a page names.
fn walked(page: &Walked) -> Vec<&str> {
    page.found()
        .iter()
        .map(|found| found.path().as_str())
        .collect()
}

#[test]
fn a_walk_names_the_files_below_a_directory_in_the_order_of_their_paths() {
    let files = FakeFiles::new();
    for path in ["b/z", "b/a", "b/deep/inside", "b/deep.txt", "other", "bb/x"] {
        finished(files.write(&below(path), vec![], Kept::OWNER)).unwrap();
    }
    finished(files.make_directory(&below("b/empty"), Kept::OWNER)).unwrap();
    let b = below("b");
    let start = Cursor::start();
    let all = finished(files.walk(Place::Root, Walk::deep(), &start))
        .unwrap()
        .unwrap();
    assert_eq!(
        walked(&all),
        ["b/a", "b/deep.txt", "b/deep/inside", "b/z", "bb/x", "other"]
    );
    assert_eq!(all.next(), None);
    assert!(
        all.found()
            .iter()
            .all(|found| found.kind() == EntryKind::File)
    );
    let alone = finished(files.walk(Place::Below(&b), Walk::shallow(), &start))
        .unwrap()
        .unwrap();
    assert_eq!(walked(&alone), ["b/a", "b/deep.txt", "b/z"]);

    // A page at a time, each going on after the cursor of the one before.
    let walk = Walk::deep().by(2);
    let first = finished(files.walk(Place::Below(&b), walk, &start))
        .unwrap()
        .unwrap();
    assert_eq!(walked(&first), ["b/a", "b/deep.txt"]);
    let next = first.next().unwrap();
    assert!(next.as_str().starts_with("w1.memory.d.2."), "{next}");
    let second = finished(files.walk(Place::Below(&b), walk, next))
        .unwrap()
        .unwrap();
    assert_eq!(walked(&second), ["b/deep/inside", "b/z"]);
    assert_eq!(second.next(), None);

    // The bounds are the listing's, and a cursor of another's is refused.
    let shallowly = finished(files.walk(Place::Root, Walk::deep().within_depth(2), &start));
    assert_eq!(reason(shallowly), FilesErrorKind::TooDeep);
    let few = finished(files.walk(Place::Root, Walk::deep().at_most(5), &start));
    assert_eq!(reason(few), FilesErrorKind::TooLarge);
    // The count goes on with the cursor: two were named, and one more is
    // the third.
    let counted = finished(files.walk(Place::Below(&b), walk.at_most(2), next));
    assert_eq!(reason(counted), FilesErrorKind::TooLarge);
    let within = finished(files.walk(Place::Below(&b), walk.at_most(4), next));
    assert_eq!(within.map(|page| page.is_some()), Ok(true));
    let foreign = Cursor::new(next.as_str().replacen("memory", "std", 1));
    let refused = finished(files.walk(Place::Below(&b), walk, &foreign));
    assert_eq!(reason(refused), FilesErrorKind::BadCursor);
    // The cursor is of the walk of `b`: the root holds its place too, and
    // takes it no more than another directory does.
    let above = finished(files.walk(Place::Root, walk, next));
    assert_eq!(reason(above), FilesErrorKind::BadCursor);
}

#[test]
fn a_walk_is_of_a_directory_that_is_there() {
    let files = FakeFiles::new();
    finished(files.write(&below("other"), vec![], Kept::OWNER)).unwrap();
    let empty = below("empty");
    finished(files.make_directory(&empty, Kept::OWNER)).unwrap();
    let start = Cursor::start();
    let walk = |path: &str, files: &FakeFiles| {
        let place = below(path);
        finished(files.walk(Place::Below(&place), Walk::deep(), &start))
    };
    assert_eq!(walk("empty", &files), Ok(Some(Walked::new(vec![], None))));
    for nothing in ["absent", "nowhere/absent", "empty/absent"] {
        assert_eq!(walk(nothing, &files), Ok(None), "{nothing}");
    }
    for no_directory in ["other", "other/below"] {
        assert_eq!(
            reason(walk(no_directory, &files)),
            FilesErrorKind::Escaped,
            "{no_directory}"
        );
    }
    // A cursor is read before the directory is looked at.
    let bad = Cursor::new("next");
    let absent = below("absent");
    assert_eq!(
        reason(finished(files.walk(
            Place::Below(&absent),
            Walk::deep(),
            &bad
        ))),
        FilesErrorKind::BadCursor
    );
    // A walk is a look at its place, and one told to fail names nothing.
    assert_eq!(files.looks(&absent), 2);
    let full = FilesError::new(FilesErrorKind::Refused, &empty, "the disk is full");
    files.fail_next(full.clone());
    assert_eq!(
        finished(files.walk(Place::Below(&empty), Walk::deep(), &start)),
        Err(full)
    );
}

#[test]
fn a_directory_in_memory_takes_files_in_pieces() {
    let files = FakeFiles::new();
    for _ in 0..2 {
        finished(staged_conformance().run(&files)).unwrap();
    }
}

#[test]
fn a_staged_file_that_refuses_a_piece_is_spent() {
    let files = FakeFiles::new();
    let at = below("in/file");
    let mut staged = finished(files.stage(&at, Kept::OWNER)).unwrap();
    assert_eq!(files.directory_mode(&below("in")), Some(0o700));
    files.fail_next(FilesError::new(FilesErrorKind::Refused, &at, "full"));
    let full = finished(staged.add_boxed(b"a".to_vec())).unwrap_err();
    assert_eq!(full.detail(), "full");
    let spent = finished(staged.land_boxed()).unwrap_err();
    assert_eq!(spent.detail(), "the file is no longer being written");
    assert_eq!(files.paths(), Vec::<String>::new());
}

#[test]
fn what_a_crash_left_is_swept_by_its_age_and_a_few_at_a_time() {
    let files = FakeFiles::new();
    let at = |seconds| {
        UNIX_EPOCH
            .checked_add(Duration::from_secs(seconds))
            .unwrap()
    };
    for seconds in [1, 2, 3, 4] {
        files.leave_staged(at(seconds));
    }
    assert_eq!(finished(files.sweep(at(4), 2)), Ok(2));
    assert_eq!(finished(files.sweep(at(4), 2)), Ok(1));
    assert_eq!(finished(files.sweep(at(4), 2)), Ok(0));
    assert_eq!(finished(files.sweep(at(5), 2)), Ok(1));
}

#[test]
fn a_directory_in_memory_hands_files_out_in_pieces() {
    let files = FakeFiles::new();
    for _ in 0..2 {
        finished(opened_conformance().run(&files)).unwrap();
    }
}

#[test]
fn a_file_opened_is_changed_once_it_is_written_moved_or_taken_away() {
    let (at, elsewhere) = (below("file"), below("moved"));
    let kept = Kept::OWNER;
    let changes: [fn(&FakeFiles, &Below, &Below, Kept); 3] = [
        |files, at, _, kept| finished(files.write(at, b"kept".to_vec(), kept)).unwrap(),
        |files, at, to, kept| assert!(finished(files.rename(at, to, kept)).unwrap()),
        |files, at, _, _| assert!(finished(files.remove(at)).unwrap()),
    ];
    for change in changes {
        let files = FakeFiles::new();
        finished(files.write(&at, b"kept".to_vec(), kept)).unwrap();
        let mut file = finished(files.open(&at)).unwrap().unwrap();
        assert_eq!(finished(file.read_boxed(1, 2)), Ok(b"ep".to_vec()));
        assert_eq!(files.reads(&at), 2);
        change(&files, &at, &elsewhere, kept);
        let refused = finished(file.read_boxed(3, 1));
        assert_eq!(reason(refused), FilesErrorKind::Changed);
    }
}

#[test]
fn what_is_not_flushed_is_done_and_what_else_fails_is_not() {
    let files = FakeFiles::new();
    let at = below("kept");
    let fails = |reason| FilesError::new(reason, &at, "");
    files.fail_next(fails(FilesErrorKind::Refused));
    let refused = finished(files.write(&at, b"a".to_vec(), Kept::OWNER));
    assert_eq!(refused.unwrap_err().reason(), FilesErrorKind::Refused);
    assert_eq!(files.paths().len(), 0);

    files.fail_writes(&at, Fails::Once, fails(FilesErrorKind::Unflushed));
    let unflushed = finished(files.create(&at, b"a".to_vec(), Kept::OWNER));
    assert_eq!(unflushed.unwrap_err().reason(), FilesErrorKind::Unflushed);
    assert_eq!(files.paths(), ["kept"]);
    // What is refused on its own account is said so, flushed or not.
    files.fail_next(fails(FilesErrorKind::Unflushed));
    let inside = finished(files.write(&below("kept/b"), Vec::new(), Kept::OWNER));
    assert_eq!(inside.unwrap_err().reason(), FilesErrorKind::Escaped);
}
