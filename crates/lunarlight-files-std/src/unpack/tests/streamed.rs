//! An archive that arrives in pieces, and what is left where it does not end.

use super::*;

/// `archive` unpacked below `into` in pieces of `cut` bytes.
fn streamed(
    files: &Directory,
    archive: &[u8],
    cut: usize,
    into: Place<'_>,
    how: Unpack,
) -> Result<Unpacked, UnpackError> {
    let mut unpacking = files.unpacking(into, how);
    for piece in archive.chunks(cut) {
        unpacking.push(piece)?;
    }
    unpacking.finish()
}

#[test]
fn an_archive_that_arrives_in_pieces_is_unpacked_as_a_whole_one_is() {
    let long = vec![b'x'; 40_000];
    let tar = archive(&[
        directory("d/"),
        file("d/a", b"first"),
        file("big", &long),
        file("empty", b""),
        other("link", EntryKind::SymbolicLink),
        file("top/in", b"in"),
    ]);
    let gzip = lunarlight_gzip::Limits::new();
    let into = below("one/two");
    let passing = Unpack::new().passing_over_others(true);
    for (at, (packed, how)) in [
        (tar.clone(), passing),
        (gzipped(&tar), passing.gzipped(gzip)),
    ]
    .into_iter()
    .enumerate()
    {
        let dir = scratch(&format!("unpack-streamed-{at}"));
        let files = Directory::new(dir.path());
        for (cut, name) in [(1000, "a"), (1 << 20, "b"), (packed.len(), "whole")] {
            let into = below(&format!("{name}/two"));
            let place = Place::Below(&into);
            let whole = if name == "whole" {
                files.unpack(&packed, place, how)
            } else {
                streamed(&files, &packed, cut, place, how)
            };
            let whole = whole.unwrap();
            let expected = ["d/a", "big", "empty", "top/in"].map(|it| format!("{name}/two/{it}"));
            assert_eq!(whole.files(), expected.map(|path| below(&path)));
            assert_eq!(whole.directories(), [below(&format!("{name}/two/d"))]);
            assert_eq!(whole.passed_over().len(), 1);
            let root = dir.path().join(name).join("two");
            assert_eq!(names(&root), ["big", "d", "empty", "top"]);
            assert_eq!(std::fs::read(root.join("big")).unwrap(), long);
            assert_eq!(text(&root.join("top/in")), "in");
        }
        assert_eq!(names(dir.path()), ["a", "b", "whole"]);
        // Each refusal is the same too.
        for refusing in [
            how.passing_over_others(false),
            how.limits(Limits::new().depth(1)),
        ] {
            let whole = files.unpack(&packed, Place::Below(&into), refusing);
            let pieces = streamed(&files, &packed, 700, Place::Below(&into), refusing);
            assert!(whole.is_err());
            assert_eq!(pieces, whole);
        }
        assert_eq!(names(dir.path()), ["a", "b", "whole"]);
    }
}

#[test]
fn nothing_is_at_its_place_before_the_archive_ended_and_nothing_is_left_where_it_does_not() {
    let dir = scratch("unpack-unfinished");
    std::fs::create_dir(dir.path().join("d")).unwrap();
    let files = Directory::new(dir.path()).writing_as("notes").unwrap();
    let packed = archive(&[file("d/a", b"a"), file("b", b"b")]);
    let cut = packed.len() - 600;
    let begun = || {
        let mut unpacking = files.unpacking(Place::Root, Unpack::new());
        unpacking.push(&packed[..cut]).unwrap();
        // All of it is under one hidden name that a sweep knows.
        let standing = names(dir.path());
        assert_eq!(standing.len(), 2, "{standing:?}");
        assert!(standing[0].ends_with(".writing") && standing[0].contains(".notes."));
        assert_eq!(names(&dir.path().join("d")), Vec::<String>::new());
        unpacking
    };
    let UnpackError::Archive(error) = begun().finish().unwrap_err() else {
        panic!("the archive was cut short");
    };
    assert_eq!(error.reason(), Kind::Truncated);
    assert_eq!(names(dir.path()), ["d"]);

    drop(begun());
    assert_eq!(names(dir.path()), ["d"]);

    // What was refused is refused again, and by then nothing is left.
    let mut refused = begun();
    let shown = format!("{refused:?}");
    assert!(shown.ends_with("refused: false, .. }"), "{shown}");
    let error = refused.push(&[1; 1024]).unwrap_err();
    assert_eq!(names(dir.path()), ["d"]);
    assert_eq!(refused.push(b"").unwrap_err(), error);
    assert_eq!(refused.finish().unwrap_err(), error);

    let mut whole = begun();
    whole.push(&packed[cut..]).unwrap();
    assert_eq!(names(&dir.path().join("d")), Vec::<String>::new());
    assert_eq!(whole.finish().unwrap().files(), each_below(&["d/a", "b"]));
    assert_eq!(names(dir.path()), ["b", "d"]);
}

#[test]
fn a_name_taken_deep_in_what_is_there_puts_back_all_that_was_moved() {
    for streams in [false, true] {
        let dir = scratch(&format!("unpack-all-or-none-{streams}"));
        let files = Directory::new(dir.path());
        std::fs::create_dir_all(dir.path().join("z/in")).unwrap();
        std::fs::write(dir.path().join("z/in/kept"), "kept").unwrap();
        let packed = archive(&[
            file("a", b"a"),
            directory("new/"),
            file("z/b", b"b"),
            file("z/in/kept", b"over"),
        ]);
        let refused = if streams {
            streamed(&files, &packed, 512, Place::Root, Unpack::new())
        } else {
            files.unpack(&packed, Place::Root, Unpack::new())
        };
        assert_eq!(refused, Err(UnpackError::Taken(below("z/in/kept"))));
        assert_eq!(names(dir.path()), ["z"]);
        assert_eq!(names(&dir.path().join("z")), ["in"]);
        assert_eq!(text(&dir.path().join("z/in/kept")), "kept");
    }
}

#[test]
fn an_archive_larger_than_the_bound_on_all_of_it_leaves_nothing() {
    let dir = scratch("unpack-bound");
    let files = Directory::new(dir.path());
    let packed = archive(&[file("a", &[1; 600]), file("b", &[2; 401])]);
    let most = |most| Unpack::new().limits(Limits::new().total_bytes(most));
    let whole = files.unpack(&packed, Place::Root, most(1000)).unwrap_err();
    let pieces = streamed(&files, &packed, 100, Place::Root, most(1000)).unwrap_err();
    assert_eq!(pieces, whole);
    let UnpackError::Archive(error) = whole else {
        panic!("{whole:?}");
    };
    assert_eq!(error.reason(), Kind::TooLarge { most: 1000 });
    assert_eq!(names(dir.path()), Vec::<String>::new());
    assert!(streamed(&files, &packed, 100, Place::Root, most(1001)).is_ok());
}

#[test]
fn an_entry_that_is_not_made_is_told_by_its_name_and_its_kind() {
    let dir = scratch("unpack-told");
    let files = Directory::new(dir.path());
    // A type of the writer's own, made of a pipe's header.
    let mut packed = archive(&[other("own", EntryKind::Fifo), file("a", b"a")]);
    packed[156] = b'Z';
    let packed = named(packed, 0, b"own");
    for how in [Unpack::new(), Unpack::new().passing_over_others(true)] {
        let whole = files.unpack(&packed, Place::Root, how);
        if how.passes {
            let whole = whole.unwrap();
            let [told] = whole.passed_over() else {
                panic!("{whole:?}");
            };
            assert_eq!((told.path(), told.kind()), (Some("own"), EntryKind::Other));
            assert_eq!(told.path_bytes(), b"own");
        } else {
            let refused = UnpackError::Other {
                path: "own".to_owned(),
                kind: EntryKind::Other,
            };
            assert_eq!(whole, Err(refused));
            assert_eq!(names(dir.path()), Vec::<String>::new());
        }
    }
    // One whose path leaves the directory refuses the archive either way.
    let climbs = named(packed, 0, b"../");
    let passing = Unpack::new().passing_over_others(true);
    let refused = files.unpack(&climbs, Place::Root, passing).unwrap_err();
    assert_eq!(refused.kind(), "archive");
}

#[test]
fn a_file_and_a_directory_have_the_time_the_archive_says_where_that_is_asked_for() {
    let time = Time::new(1_000_000_000, 0).unwrap();
    let at = SystemTime::try_from(time).unwrap();
    let packed = archive(&[
        directory("d/").modified_at(time),
        directory("d/in/").modified_at(time),
        file("d/in/a", b"a").modified_at(time),
        directory("there/").modified_at(time),
        file("there/b", b"b").modified_at(time),
    ]);
    for asked in [true, false] {
        let dir = scratch(&format!("unpack-times-{asked}"));
        std::fs::create_dir(dir.path().join("there")).unwrap();
        let files = Directory::new(dir.path());
        let how = Unpack::new().times(asked);
        files.unpack(&packed, Place::Root, how).unwrap();
        for path in ["d", "d/in", "d/in/a", "there/b"] {
            let changed = std::fs::metadata(dir.path().join(path)).unwrap();
            assert_eq!(changed.modified().unwrap() == at, asked, "{path}");
        }
        // A directory that was there keeps its own.
        let there = std::fs::metadata(dir.path().join("there")).unwrap();
        assert_ne!(there.modified().unwrap(), at);
    }
}

// Windows takes no directory away that holds a file that is open.
#[cfg(unix)]
#[test]
fn a_hidden_directory_that_is_gone_as_times_are_given_leaves_nothing() {
    let time = Time::new(1_000_000_000, 0).unwrap();
    let packed = archive(&[file("a", b"a").modified_at(time)]);
    let dir = scratch("unpack-untouched");
    let files = Directory::new(dir.path());
    let mut unpacking = files.unpacking(Place::Root, Unpack::new().times(true));
    unpacking.push(&packed).unwrap();
    let hidden = names(dir.path());
    assert_eq!(hidden.len(), 1);
    std::fs::remove_dir_all(dir.path().join(&hidden[0])).unwrap();
    assert_eq!(unpacking.finish().unwrap_err().kind(), "files");
    assert_eq!(names(dir.path()), Vec::<String>::new());
}

#[test]
fn what_a_process_that_died_was_unpacking_is_swept_once_all_of_it_is_old() {
    let dir = scratch("unpack-swept");
    let files = Directory::new(dir.path()).writing_as("notes").unwrap();
    let aside = dir.path().join(".unpacked.notes.1.2.writing");
    std::fs::create_dir_all(aside.join("d")).unwrap();
    std::fs::write(aside.join("d/a"), "a").unwrap();
    let old = SystemTime::now() - Duration::from_hours(2);
    let hour = SystemTime::now() - Duration::from_hours(1);
    let later = SystemTime::now() + Duration::from_hours(1);
    let held = std::fs::File::options().write(true).open(aside.join("d/a"));
    let times = std::fs::FileTimes::new().set_modified(old);
    held.unwrap().set_times(times).unwrap();
    // The directories are new, though the file says an old time.
    assert_eq!(files.sweep_blocking(hour, 9), Ok(0));
    let others = Directory::new(dir.path()).writing_as("other").unwrap();
    assert_eq!(others.sweep_blocking(later, 9), Ok(0));
    assert_eq!(files.sweep_blocking(later, 9), Ok(1));
    assert_eq!(names(dir.path()), Vec::<String>::new());
}
