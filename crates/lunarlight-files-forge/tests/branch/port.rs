//! What each call of the port is on a forge, past what the suite asks.

use std::time::{Duration, SystemTime};

use lunarlight_files::{Entry, EntryKind, Files as _, FilesErrorKind, Kept, Place};
use lunarlight_files_forge::{BranchFiles, MOST_TRIES};
use lunarlight_forge::Forge;

use super::stand::{BRANCH, Stand, several_of};
use super::{FORGES, below, driven, files};

/// The request that writes one file on `forge`, by its method and path.
fn write_of(forge: Forge) -> &'static str {
    match forge {
        Forge::GitHub => "PUT /contents/",
        Forge::GitLab => "POST /repository/commits",
        Forge::Forgejo => "POST /contents/",
    }
}

/// The request that takes one file away on `forge`, by its method and path.
fn removal_of(forge: Forge) -> &'static str {
    match forge {
        Forge::GitLab => "POST /repository/commits",
        Forge::GitHub | Forge::Forgejo => "DELETE /contents/",
    }
}

/// The request that reads the file `a` on `forge`.
fn read_of(forge: Forge) -> &'static str {
    match forge {
        Forge::GitLab => "GET /repository/files/a",
        Forge::GitHub | Forge::Forgejo => "GET /contents/a",
    }
}

/// The reason `answer` was refused for.
fn reason<T: std::fmt::Debug>(answer: Result<T, lunarlight_files::FilesError>) -> FilesErrorKind {
    answer.unwrap_err().reason()
}

#[test]
fn a_directory_outlives_its_files_by_a_marker_no_listing_names() {
    for forge in FORGES {
        let stand = Stand::new(forge);
        let files = files(&stand);
        let (one, other) = (below("kept/one"), below("kept/other"));
        driven(files.write(&one, b"1".to_vec(), Kept::PRIVATE)).unwrap();
        driven(files.write(&other, b"2".to_vec(), Kept::PRIVATE)).unwrap();
        assert_eq!(stand.file("kept/.gitkeep"), None, "{forge:?}");
        // The marker is made with the first file taken away, whatever else
        // the directory holds, and in the same commit.
        let before = stand.messages().len();
        assert!(driven(files.remove(&one)).unwrap());
        assert_eq!(stand.messages().len(), before + 1, "{forge:?}");
        assert_eq!(stand.file("kept/.gitkeep"), Some(Vec::new()), "{forge:?}");
        assert_eq!(stand.file("kept/one"), None);
        assert!(driven(files.remove(&other)).unwrap());
        assert!(!driven(files.remove(&other)).unwrap());
        assert!(driven(files.exists(&below("kept"))).unwrap(), "{forge:?}");
        let listed = driven(files.list(Place::Below(&below("kept")), 0)).unwrap();
        assert_eq!(listed, Some(Vec::new()), "{forge:?}");
        assert_eq!(stand.file("kept/.gitkeep"), Some(Vec::new()));
        // A file at the root leaves no marker: the root is always there.
        driven(files.write(&below("top"), b"3".to_vec(), Kept::PRIVATE)).unwrap();
        assert!(driven(files.remove(&below("top"))).unwrap());
        assert_eq!(stand.file(".gitkeep"), None, "{forge:?}");
        assert_eq!(stand.strays(), Vec::<String>::new(), "{forge:?}");
    }
}

#[test]
fn a_directory_made_holds_its_marker_alone_and_one_named_otherwise_where_told() {
    for forge in FORGES {
        let stand = Stand::new(forge);
        let files = files(&stand).marker(".keep").unwrap();
        assert!(driven(files.make_directory(&below("made/deep"), Kept::PRIVATE)).unwrap());
        assert!(!driven(files.make_directory(&below("made/deep"), Kept::PRIVATE)).unwrap());
        assert!(!driven(files.make_directory(&below("made"), Kept::PRIVATE)).unwrap());
        assert_eq!(stand.file("made/deep/.keep"), Some(Vec::new()), "{forge:?}");
        let unmade = reason(driven(
            files.make_directory(&below("other/deep"), Kept::PRIVATE.making(false)),
        ));
        assert_eq!(unmade, FilesErrorKind::Absent, "{forge:?}");
        let listed = driven(files.list(Place::Below(&below("made")), 4)).unwrap();
        assert_eq!(listed, Some(vec![Entry::new("deep", EntryKind::Directory)]));
        // The name kept is the marker's, and the usual one is a file's.
        let named = reason(driven(files.write(
            &below("made/.keep"),
            Vec::new(),
            Kept::PRIVATE,
        )));
        assert_eq!(named, FilesErrorKind::Refused, "{forge:?}");
        driven(files.write(&below("made/.gitkeep"), b"mine".to_vec(), Kept::PRIVATE)).unwrap();
        assert_eq!(stand.file("made/.gitkeep"), Some(b"mine".to_vec()));
    }
}

#[test]
fn a_directory_is_taken_away_by_its_marker_where_it_holds_nothing_else() {
    for forge in FORGES {
        let stand = Stand::new(forge);
        let files = files(&stand);
        let remove = |at: &str| driven(files.remove_directory(&below(at)));
        assert!(driven(files.make_directory(&below("made/deep"), Kept::PRIVATE)).unwrap());
        driven(files.write(&below("made/kept"), b"1".to_vec(), Kept::PRIVATE)).unwrap();
        assert_eq!(reason(remove("made")), FilesErrorKind::Refused, "{forge:?}");
        assert_eq!(
            reason(remove("made/kept")),
            FilesErrorKind::Escaped,
            "{forge:?}"
        );
        // The directory above holds no marker of its own, and is given one
        // in the commit that takes the one below away.
        assert_eq!(stand.file("made/.gitkeep"), None, "{forge:?}");
        let before = stand.messages().len();
        assert_eq!(remove("made/deep"), Ok(true), "{forge:?}");
        assert_eq!(stand.messages().len(), before + 1, "{forge:?}");
        assert_eq!(stand.file("made/deep/.gitkeep"), None, "{forge:?}");
        assert_eq!(stand.file("made/.gitkeep"), Some(Vec::new()), "{forge:?}");
        assert_eq!(remove("made/deep"), Ok(false), "{forge:?}");
        assert_eq!(remove("never/there"), Ok(false), "{forge:?}");
        // Once its file is gone it holds its marker alone, and the root,
        // which is always there, is given none.
        assert!(driven(files.remove(&below("made/kept"))).unwrap());
        assert_eq!(remove("made"), Ok(true), "{forge:?}");
        assert!(!driven(files.exists(&below("made"))).unwrap(), "{forge:?}");
        assert_eq!(stand.file(".gitkeep"), None, "{forge:?}");
        assert_eq!(stand.strays(), Vec::<String>::new(), "{forge:?}");
    }
}

#[test]
fn a_name_the_handle_keeps_is_refused_before_anything_is_asked() {
    for forge in FORGES {
        let stand = Stand::new(forge);
        let files = files(&stand);
        let (marker, guard) = (below("a/.gitkeep"), below(".guard/x"));
        for kept in [&marker, &guard] {
            let refused = [
                reason(driven(files.read(kept, 8))),
                reason(driven(files.write(kept, Vec::new(), Kept::PRIVATE))),
                reason(driven(files.remove(kept))),
                reason(driven(files.create(kept, Vec::new(), Kept::PRIVATE))),
                reason(driven(files.rename(kept, &below("free"), Kept::PRIVATE))),
                reason(driven(files.rename(
                    &below("README.md"),
                    kept,
                    Kept::PRIVATE,
                ))),
                reason(driven(files.exists(kept))),
                reason(driven(files.make_directory(kept, Kept::PRIVATE))),
                reason(driven(files.remove_directory(kept))),
                reason(driven(files.list(Place::Below(kept), 8))),
                reason(driven(files.modified(kept))),
                reason(driven(files.held(kept, 8))),
            ];
            assert_eq!(refused, [FilesErrorKind::Refused; 12], "{forge:?} {kept}");
        }
        assert_eq!(stand.asked(), Vec::<String>::new(), "{forge:?}");
    }
}

#[test]
fn a_link_or_a_submodule_is_never_followed_replaced_or_taken_away() {
    for forge in FORGES {
        let stand = Stand::new(forge);
        stand.planted("links/link", b"../README.md", "120000");
        stand.planted("links/module", b"", "160000");
        let head = stand.head();
        let files = files(&stand);
        for name in ["links/link", "links/module"] {
            let at = below(name);
            let escaped = [
                reason(driven(files.read(&at, 64))),
                reason(driven(files.write(&at, b"over".to_vec(), Kept::PRIVATE))),
                reason(driven(files.remove(&at))),
                reason(driven(files.exists(&at))),
                reason(driven(files.make_directory(&at, Kept::PRIVATE))),
                reason(driven(files.remove_directory(&at))),
                reason(driven(files.list(Place::Below(&at), 8))),
                reason(driven(files.modified(&at))),
                reason(driven(files.rename(
                    &at,
                    &below("links/moved"),
                    Kept::PRIVATE,
                ))),
                // Nothing is below it: it is no directory on the way.
                reason(driven(files.read(&below(&format!("{name}/below")), 64))),
                reason(driven(files.write(
                    &below(&format!("{name}/below")),
                    Vec::new(),
                    Kept::PRIVATE,
                ))),
            ];
            assert_eq!(escaped, [FilesErrorKind::Escaped; 11], "{forge:?} {name}");
            // A name that is taken is not made at, whatever takes it.
            assert!(!driven(files.create(&at, Vec::new(), Kept::PRIVATE)).unwrap());
            assert!(!driven(files.rename(&below("README.md"), &at, Kept::PRIVATE)).unwrap());
        }
        let listed = driven(files.list(Place::Below(&below("links")), 8)).unwrap();
        let other = |name| Entry::new(name, EntryKind::Other);
        assert_eq!(
            listed,
            Some(vec![other("link"), other("module")]),
            "{forge:?}"
        );
        assert_eq!(stand.head(), head, "{forge:?}");
        assert_eq!(stand.strays(), Vec::<String>::new(), "{forge:?}");
    }
}

#[test]
fn an_executable_file_is_read_and_written_and_never_moved() {
    for forge in FORGES {
        let stand = Stand::new(forge);
        stand.planted("bin/run", b"#!/bin/sh\n", "100755");
        let files = files(&stand);
        let run = below("bin/run");
        assert_eq!(
            driven(files.read(&run, 64)).unwrap(),
            Some(b"#!/bin/sh\n".to_vec())
        );
        let listed = driven(files.list(Place::Below(&below("bin")), 8)).unwrap();
        assert_eq!(listed, Some(vec![Entry::new("run", EntryKind::File)]));
        let head = stand.head();
        let moved = reason(driven(files.rename(&run, &below("bin/ran"), Kept::PRIVATE)));
        assert_eq!(moved, FilesErrorKind::Unsupported, "{forge:?}");
        let directory = reason(driven(files.rename(
            &below("bin"),
            &below("sbin"),
            Kept::PRIVATE,
        )));
        assert_eq!(directory, FilesErrorKind::Unsupported, "{forge:?}");
        assert_eq!(stand.head(), head, "{forge:?}");
        driven(files.write(&run, b"#!/bin/true\n".to_vec(), Kept::PRIVATE)).unwrap();
        assert_eq!(stand.file("bin/run"), Some(b"#!/bin/true\n".to_vec()));
    }
}

#[test]
fn a_move_is_one_commit_that_leaves_the_directory_it_took_the_file_from() {
    for forge in FORGES {
        let stand = Stand::new(forge);
        let files = files(&stand);
        driven(files.write(&below("from/file"), b"moved".to_vec(), Kept::PRIVATE)).unwrap();
        let commits = stand.messages().len();
        let unmade = reason(driven(files.rename(
            &below("from/file"),
            &below("to/deep/file"),
            Kept::PRIVATE.making(false),
        )));
        assert_eq!(unmade, FilesErrorKind::Absent, "{forge:?}");
        assert!(
            driven(files.rename(&below("from/file"), &below("to/deep/file"), Kept::PRIVATE))
                .unwrap()
        );
        assert_eq!(stand.messages().len(), commits + 1, "{forge:?}");
        assert_eq!(stand.file("to/deep/file"), Some(b"moved".to_vec()));
        assert_eq!(stand.file("from/file"), None);
        assert_eq!(stand.file("from/.gitkeep"), Some(Vec::new()), "{forge:?}");
        // Back into a directory that holds its marker: none is made twice.
        assert!(
            driven(files.rename(
                &below("to/deep/file"),
                &below("from/file"),
                Kept::PRIVATE.making(false)
            ))
            .unwrap()
        );
        assert_eq!(
            stand.file("to/deep/.gitkeep"),
            Some(Vec::new()),
            "{forge:?}"
        );
        assert!(
            driven(files.rename(&below("from/file"), &below("from/again"), Kept::PRIVATE)).unwrap()
        );
        assert_eq!(stand.file("from/again"), Some(b"moved".to_vec()));
        assert_eq!(stand.strays(), Vec::<String>::new(), "{forge:?}");
    }
}

#[test]
fn where_the_branch_is_not_there_a_read_finds_nothing_and_a_write_is_absent() {
    for forge in FORGES {
        let stand = Stand::without_branch(forge);
        let files = BranchFiles::new(stand.repository(), BRANCH, &stand).unwrap();
        let at = below("a/b");
        assert_eq!(driven(files.read(&at, 8)).unwrap(), None);
        assert_eq!(driven(files.held(&at, 8)).unwrap(), None);
        assert!(!driven(files.exists(&at)).unwrap());
        assert!(!driven(files.remove(&at)).unwrap());
        assert!(!driven(files.remove_directory(&at)).unwrap());
        assert_eq!(driven(files.modified(&at)).unwrap(), None);
        assert_eq!(driven(files.list(Place::Root, 8)).unwrap(), None);
        assert_eq!(driven(files.list(Place::Below(&at), 8)).unwrap(), None);
        let absent = [
            reason(driven(files.write(&at, Vec::new(), Kept::PRIVATE))),
            reason(driven(files.create(&at, Vec::new(), Kept::PRIVATE))),
            reason(driven(files.rename(&at, &below("c"), Kept::PRIVATE))),
            reason(driven(files.make_directory(&at, Kept::PRIVATE))),
        ];
        assert_eq!(absent, [FilesErrorKind::Absent; 4], "{forge:?}");
        // One read of the branch a call, and nothing after it.
        assert_eq!(stand.asked().len(), 12, "{forge:?}");
        assert_eq!(stand.count("ranches/state"), 12, "{forge:?}");
    }
}

#[test]
fn everything_after_the_branch_is_read_at_the_commit_it_was_at() {
    for forge in FORGES {
        let stand = Stand::new(forge);
        stand.put("a/b", b"held");
        let files = files(&stand);
        let at = below("a/b");
        driven(files.read(&at, 8)).unwrap();
        driven(files.exists(&at)).unwrap();
        driven(files.list(Place::Below(&below("a")), 8)).unwrap();
        driven(files.modified(&at)).unwrap();
        let head = stand.head();
        for line in stand.asked() {
            let branch = line.contains("ranches/state");
            assert!(branch || line.contains(&head), "{forge:?}: {line}");
        }
        assert_eq!(stand.count("ranches/state"), 4, "{forge:?}");
        assert_eq!(stand.strays(), Vec::<String>::new(), "{forge:?}");
    }
}

#[test]
fn a_read_takes_a_file_of_its_bound_and_none_past_it() {
    for forge in FORGES {
        let stand = Stand::new(forge);
        stand.put("a/b", b"12345");
        let files = files(&stand);
        let at = below("a/b");
        assert_eq!(driven(files.read(&at, 5)).unwrap(), Some(b"12345".to_vec()));
        assert_eq!(driven(files.read(&at, 6)).unwrap(), Some(b"12345".to_vec()));
        let reads = stand.count("a/b?").max(stand.count("a%2Fb?"));
        let refused = driven(files.read(&at, 4)).unwrap_err();
        assert_eq!(refused.reason(), FilesErrorKind::TooLarge, "{forge:?}");
        let after = stand.count("a/b?").max(stand.count("a%2Fb?"));
        // The tree says how much the file holds on GitHub and Forgejo, so
        // none of it is asked for; GitLab's says nothing, and it is read.
        let read = usize::from(forge == Forge::GitLab);
        assert_eq!(after - reads, read, "{forge:?}");
    }
}

#[test]
fn a_listing_takes_as_many_names_as_its_bound_the_markers_not_counted() {
    for forge in FORGES {
        let stand = Stand::new(forge);
        stand.put("dir/b", b"");
        stand.put("dir/a/deep", b"");
        stand.put("dir/.gitkeep", b"");
        let files = files(&stand);
        let dir = below("dir");
        let listed = driven(files.list(Place::Below(&dir), 2)).unwrap();
        let expected = vec![
            Entry::new("a", EntryKind::Directory),
            Entry::new("b", EntryKind::File),
        ];
        assert_eq!(listed, Some(expected), "{forge:?}");
        let refused = driven(files.list(Place::Below(&dir), 1)).unwrap_err();
        assert_eq!(refused.reason(), FilesErrorKind::TooLarge, "{forge:?}");
        // What is a file is no directory, and what is not there is none.
        let file = reason(driven(files.list(Place::Below(&below("dir/b")), 8)));
        assert_eq!(file, FilesErrorKind::Escaped, "{forge:?}");
        let through = reason(driven(files.list(Place::Below(&below("dir/b/c")), 8)));
        assert_eq!(through, FilesErrorKind::Escaped, "{forge:?}");
        assert_eq!(
            driven(files.list(Place::Below(&below("dir/c")), 8)).unwrap(),
            None
        );
        assert_eq!(
            driven(files.list(Place::Below(&below("no/dir")), 8)).unwrap(),
            None
        );
    }
}

#[test]
fn the_root_of_a_directory_that_is_not_there_yet_lists_nothing() {
    for forge in FORGES {
        let stand = Stand::new(forge);
        let files = files(&stand).below(&below("not/yet"));
        assert_eq!(
            driven(files.list(Place::Root, 0)).unwrap(),
            Some(Vec::new())
        );
        assert!(
            driven(files.create(&below("first"), b"1".to_vec(), Kept::PRIVATE.making(false)))
                .unwrap()
        );
        assert_eq!(
            stand.file("not/yet/first"),
            Some(b"1".to_vec()),
            "{forge:?}"
        );
        // Below a directory the guard's name is anyone's.
        driven(files.write(&below(".guard/mine"), b"2".to_vec(), Kept::PRIVATE)).unwrap();
        let listed = driven(files.list(Place::Root, 2)).unwrap().unwrap();
        let names: Vec<&str> = listed.iter().map(Entry::name).collect();
        assert_eq!(names, [".guard", "first"], "{forge:?}");
    }
}

#[test]
fn a_path_was_last_changed_when_the_last_commit_that_changed_it_was_made() {
    let made = |number: u64| SystemTime::UNIX_EPOCH + Duration::from_secs(1_772_359_200 + number);
    for forge in FORGES {
        let stand = Stand::new(forge);
        // The second commit of the branch, the third and the fourth.
        stand.put("dir/old", b"1");
        stand.put("dir/deep/new", b"2");
        stand.put("beside", b"3");
        let files = files(&stand);
        assert_eq!(
            driven(files.modified(&below("dir/old"))).unwrap(),
            Some(made(2))
        );
        assert_eq!(
            driven(files.modified(&below("dir/deep/new"))).unwrap(),
            Some(made(3))
        );
        // A directory changed when anything below it last did.
        assert_eq!(
            driven(files.modified(&below("dir"))).unwrap(),
            Some(made(3)),
            "{forge:?}"
        );
        assert_eq!(driven(files.modified(&below("dir/none"))).unwrap(), None);
        assert_eq!(driven(files.modified(&below("none/none"))).unwrap(), None);
        // A forge that names no commit of a path that stands tells no time.
        let needle = if forge == Forge::GitLab {
            "GET /repository/commits"
        } else {
            "GET /commits"
        };
        stand.answering(needle, 200, "[]");
        let untold = reason(driven(files.modified(&below("beside"))));
        assert_eq!(untold, FilesErrorKind::Unsupported, "{forge:?}");
        assert_eq!(stand.strays(), Vec::<String>::new(), "{forge:?}");
    }
}

#[test]
fn a_write_another_got_in_before_reads_again_and_lands() {
    for forge in FORGES {
        let stand = Stand::new(forge);
        stand.put("a/b", b"first");
        let files = files(&stand).message("Keep the state [skip ci]").unwrap();
        // Another replaces the file after the handle read it.
        stand.racing(&[("a/b", Some(&b"theirs"[..]))]);
        driven(files.write(&below("a/b"), b"mine".to_vec(), Kept::PRIVATE)).unwrap();
        assert_eq!(stand.file("a/b"), Some(b"mine".to_vec()), "{forge:?}");
        assert_eq!(
            stand.count(
                write_of(forge)
                    .replace("POST /contents/", "PUT /contents/")
                    .as_str()
            ),
            2,
            "{forge:?}"
        );
        assert_eq!(
            stand.messages().last().map(String::as_str),
            Some("Keep the state [skip ci]")
        );
        // Another makes the file first: it is not made over theirs.
        stand.racing(&[("a/new", Some(&b"theirs"[..]))]);
        assert!(!driven(files.create(&below("a/new"), b"mine".to_vec(), Kept::PRIVATE)).unwrap());
        assert_eq!(stand.file("a/new"), Some(b"theirs".to_vec()), "{forge:?}");
        // Another takes the file away first: it is told as not there.
        stand.racing(&[("a/new", None)]);
        assert!(!driven(files.remove(&below("a/new"))).unwrap(), "{forge:?}");
        // Another takes it away under a write: the write makes it.
        stand.racing(&[("a/b", None)]);
        driven(files.write(&below("a/b"), b"again".to_vec(), Kept::PRIVATE)).unwrap();
        assert_eq!(stand.file("a/b"), Some(b"again".to_vec()), "{forge:?}");
        assert_eq!(stand.strays(), Vec::<String>::new(), "{forge:?}");
    }
}

#[test]
fn a_commit_refused_as_a_conflict_is_tried_so_many_times_and_given_up() {
    for forge in FORGES {
        let stand = Stand::new(forge);
        let files = files(&stand);
        let at = below("fresh");
        for _ in 0..MOST_TRIES - 1 {
            stand.answering(
                write_of(forge),
                409,
                "{\"message\":\"the branch moved on\"}",
            );
        }
        driven(files.write(&at, b"1".to_vec(), Kept::PRIVATE)).unwrap();
        assert_eq!(stand.count(write_of(forge)), MOST_TRIES, "{forge:?}");
        assert_eq!(stand.file("fresh"), Some(b"1".to_vec()));

        let other = below("other");
        for _ in 0..MOST_TRIES {
            stand.answering(
                write_of(forge),
                409,
                "{\"message\":\"the branch moved on\"}",
            );
        }
        let refused = driven(files.create(&other, b"1".to_vec(), Kept::PRIVATE)).unwrap_err();
        assert_eq!(refused.reason(), FilesErrorKind::Refused, "{forge:?}");
        assert!(
            refused
                .detail()
                .starts_with("the forge refused the commit 5 times")
        );
        assert_eq!(refused.path(), "other");
        assert_eq!(stand.count(write_of(forge)), 2 * MOST_TRIES, "{forge:?}");
        assert_eq!(stand.file("other"), None, "{forge:?}");
    }
}

#[test]
fn every_call_that_writes_gives_up_after_as_many_conflicts() {
    for forge in FORGES {
        let stand = Stand::new(forge);
        stand.put("held", b"1");
        stand.put("hollow/.gitkeep", b"");
        let stood = (stand.head(), stand.paths());
        let files = files(&stand);
        // As many conflicts as a call tries, and how many times the request
        // they answer was asked before.
        let conflicts = |needle: &str| {
            for _ in 0..MOST_TRIES {
                stand.conflicting(needle);
            }
            stand.count(needle)
        };
        let tried = |needle: &str, before: usize| stand.count(needle) - before;
        let before = conflicts(write_of(forge));
        let written = driven(files.write(&below("fresh"), b"1".to_vec(), Kept::PRIVATE));
        assert_eq!(tried(write_of(forge), before), MOST_TRIES, "{forge:?}");
        let before = conflicts(write_of(forge));
        let made = driven(files.make_directory(&below("made"), Kept::PRIVATE));
        assert_eq!(tried(write_of(forge), before), MOST_TRIES, "{forge:?}");
        let before = conflicts(removal_of(forge));
        let removed = driven(files.remove(&below("held")));
        assert_eq!(tried(removal_of(forge), before), MOST_TRIES, "{forge:?}");
        let before = conflicts(several_of(forge));
        let moved = driven(files.rename(&below("held"), &below("moved"), Kept::PRIVATE));
        assert_eq!(tried(several_of(forge), before), MOST_TRIES, "{forge:?}");
        let before = conflicts(removal_of(forge));
        let unmade = driven(files.remove_directory(&below("hollow")));
        assert_eq!(tried(removal_of(forge), before), MOST_TRIES, "{forge:?}");
        let refusals = [
            (written.unwrap_err(), "fresh"),
            (made.unwrap_err(), "made"),
            (removed.unwrap_err(), "held"),
            (moved.unwrap_err(), "held"),
            (unmade.unwrap_err(), "hollow"),
        ];
        for (refused, path) in refusals {
            assert_eq!(refused.reason(), FilesErrorKind::Refused, "{forge:?}");
            assert!(
                refused
                    .detail()
                    .starts_with("the forge refused the commit 5 times"),
                "{forge:?} {refused}"
            );
            assert_eq!(refused.path(), path, "{forge:?}");
        }
        // Nothing was written: the branch is at the commit it was at.
        assert_eq!((stand.head(), stand.paths()), stood, "{forge:?}");
        assert_eq!(stand.file("held"), Some(b"1".to_vec()), "{forge:?}");
        assert_eq!(stand.strays(), Vec::<String>::new(), "{forge:?}");
    }
}

#[test]
fn a_file_listed_and_then_answered_as_not_there_is_none_and_a_move_reads_again() {
    for forge in FORGES {
        let stand = Stand::new(forge);
        stand.put("a", b"1");
        let files = files(&stand);
        // The tree lists the file, and the read of it finds none: another
        // took it away, or the forge shows the token no more of it.
        stand.answering(read_of(forge), 404, "{\"message\":\"Not Found\"}");
        let held = driven(files.held(&below("a"), 8)).unwrap();
        assert_eq!(held, None, "{forge:?}");
        // A move reads the branch again, and takes the file where it is.
        stand.answering(read_of(forge), 404, "{\"message\":\"Not Found\"}");
        let moved = driven(files.rename(&below("a"), &below("b"), Kept::PRIVATE));
        assert!(moved.unwrap(), "{forge:?}");
        assert_eq!(stand.file("a"), None, "{forge:?}");
        assert_eq!(stand.file("b"), Some(b"1".to_vec()), "{forge:?}");
        assert_eq!(stand.strays(), Vec::<String>::new(), "{forge:?}");
    }
}

#[test]
fn what_a_forge_refuses_is_refused_and_what_it_does_not_answer_unavailable_neither_tried_again() {
    for forge in FORGES {
        let stand = Stand::new(forge);
        let files = files(&stand);
        let at = below("fresh");
        stand.answering(
            write_of(forge),
            403,
            "{\"message\":\"Resource not accessible\"}",
        );
        let forbidden = driven(files.write(&at, b"1".to_vec(), Kept::PRIVATE)).unwrap_err();
        assert_eq!(forbidden.reason(), FilesErrorKind::Refused, "{forge:?}");
        assert_eq!(forbidden.path(), "fresh");
        assert_eq!(stand.count(write_of(forge)), 1, "{forge:?}");
        stand.unanswered("ranches/state");
        assert_eq!(
            reason(driven(files.read(&at, 8))),
            FilesErrorKind::Unavailable,
            "{forge:?}"
        );
        stand.answering("ranches/state", 500, "{}");
        assert_eq!(
            reason(driven(files.exists(&at))),
            FilesErrorKind::Unavailable,
            "{forge:?}"
        );
        stand.answering("tree", 500, "{}");
        assert_eq!(
            reason(driven(files.list(Place::Root, 8))),
            FilesErrorKind::Unavailable
        );
        assert_eq!(stand.file("fresh"), None, "{forge:?}");
    }
}

#[test]
fn what_is_held_names_what_a_write_replaces_it_by() {
    for forge in FORGES {
        let stand = Stand::new(forge);
        stand.put("a/b", b"held");
        let files = files(&stand);
        let held = driven(files.held(&below("a/b"), 4)).unwrap().unwrap();
        assert_eq!(held.contents(), b"held");
        assert_eq!(
            Some(held.revision().as_str().to_owned()),
            stand.revision("a/b")
        );
        let shown = format!("{held:?}");
        assert!(
            shown.contains("4 bytes") && !shown.contains("held\""),
            "{shown}"
        );
        assert_eq!(held.into_contents(), b"held");
        assert_eq!(driven(files.held(&below("a/none"), 4)).unwrap(), None);
        let directory = reason(driven(files.held(&below("a"), 4)));
        assert_eq!(directory, FilesErrorKind::Escaped, "{forge:?}");
    }
}

#[test]
fn a_directory_the_forge_lists_short_is_refused_and_never_read_as_whole() {
    // GitHub cuts a tree short past its own limit, and says so. A file
    // past the cut would be read as not there, and a write made over it.
    let stand = Stand::new(Forge::GitHub);
    let files = files(&stand);
    let cut = r#"{"sha":"t","tree":[{"path":"a","mode":"100644","type":"blob","sha":"s"}],"truncated":true}"#;
    stand.answering("GET /git/trees", 200, cut);
    let refused = driven(files.list(Place::Root, 8)).unwrap_err();
    assert_eq!(refused.reason(), FilesErrorKind::Refused);
    assert!(
        refused.detail().contains("more than the forge's listing"),
        "{refused}"
    );
    stand.answering("GET /git/trees", 200, cut);
    let written = reason(driven(files.create(
        &below("z"),
        b"1".to_vec(),
        Kept::PRIVATE,
    )));
    assert_eq!(written, FilesErrorKind::Refused);
    assert_eq!(stand.file("z"), None);
}

#[test]
fn a_file_gitlab_lists_and_then_answers_none_of_is_read_again() {
    // The tree lists the file, and the read of the last commit that
    // changed it finds none. The write then names the file's blob, which
    // is no commit, so GitLab refuses it as changed and nothing is
    // written over; the call reads again and lands.
    let stand = Stand::new(Forge::GitLab);
    stand.put("a/b", b"1");
    let files = files(&stand);
    stand.answering(
        "GET /repository/files/",
        404,
        "{\"message\":\"404 File Not Found\"}",
    );
    driven(files.write(&below("a/b"), b"2".to_vec(), Kept::PRIVATE)).unwrap();
    assert_eq!(stand.file("a/b"), Some(b"2".to_vec()));
    assert_eq!(stand.count("GET /repository/files/a%2Fb"), 2);
    assert_eq!(stand.count(write_of(Forge::GitLab)), 2);
    assert_eq!(stand.strays(), Vec::<String>::new());
}
