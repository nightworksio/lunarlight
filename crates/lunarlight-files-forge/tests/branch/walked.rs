//! The files below a directory of a branch, walked on each forge: from
//! one tree of the forge's, and a directory at a time where the forge
//! answers part of it.

use std::fmt::Write as _;

use lunarlight_files::{
    Cursor, EntryKind, Files as _, FilesError, FilesErrorKind, Kept, Place, Walk, Walked,
};
use lunarlight_files_forge::BranchFiles;
use lunarlight_forge::Forge;

use super::stand::{BRANCH, Stand};
use super::{FORGES, below, driven, files};

/// The cursor a deep walk of `directory` gives after `count` files, the
/// last at `place`, by a handle of the stand-in's branch rooted at `root`
/// and pinned to `pin`: its text, and the sum of it, of the repository,
/// the branch and the root, and of the directory.
fn sealed(
    stand: &Stand,
    root: &str,
    directory: &str,
    count: usize,
    place: &str,
    pin: &str,
) -> Cursor {
    let hex = |text: &str| {
        text.bytes().fold(String::new(), |mut digits, byte| {
            write!(digits, "{byte:02x}").unwrap();
            digits
        })
    };
    let text = format!("w1.forge.d.{count}.{}.{}", hex(place), hex(pin));
    let repository = stand.repository();
    let bound = format!(
        "{text}\0{}\n{BRANCH}\n{root}\0{directory}",
        repository.url()
    );
    let sum = bound.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |sum, byte| {
        (sum ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    });
    Cursor::new(format!("{text}.{sum:016x}"))
}

/// Every file below `tree`, as a deep walk names them: in the order of
/// their paths, a link and a submodule as what is neither a file nor a
/// directory, and the marker not at all.
const DEEP: [(&str, EntryKind); 7] = [
    ("tree/a.txt", EntryKind::File),
    ("tree/a/b", EntryKind::File),
    ("tree/a0", EntryKind::File),
    ("tree/c/d/e", EntryKind::File),
    ("tree/l", EntryKind::Other),
    ("tree/m", EntryKind::Other),
    ("tree/x", EntryKind::File),
];

/// A repository on `forge` whose branch holds the tree of [`DEEP`].
fn grown(forge: Forge) -> Stand {
    let stand = Stand::new(forge);
    for path in ["tree/a0", "tree/c/d/e", "tree/a/b", "tree/a.txt"] {
        stand.put(path, b"1");
    }
    stand.put("tree/a/.gitkeep", b"");
    stand.planted("tree/l", b"../README.md", "120000");
    stand.planted("tree/m", b"", "160000");
    stand.planted("tree/x", b"#!/bin/sh\n", "100755");
    stand
}

/// Each file `walked` names, by its path and what it is.
fn names(walked: &Walked) -> Vec<(&str, EntryKind)> {
    let found = walked.found().iter();
    found
        .map(|file| (file.path().as_str(), file.kind()))
        .collect()
}

/// Every file a walk below `directory` names, page after page.
fn all(
    files: &BranchFiles<&Stand>,
    directory: Place<'_>,
    walk: Walk,
) -> Result<Vec<(String, EntryKind)>, FilesError> {
    rest(files, directory, walk, Cursor::start())
}

/// Every file a walk below `directory` names after `after`, page after
/// page.
fn rest(
    files: &BranchFiles<&Stand>,
    directory: Place<'_>,
    walk: Walk,
    after: Cursor,
) -> Result<Vec<(String, EntryKind)>, FilesError> {
    let mut found = Vec::new();
    let mut next = Some(after);
    for _ in 0..64 {
        let Some(after) = next.take() else {
            break;
        };
        let page = driven(files.walk(directory, walk, &after))?.expect("a directory");
        found.extend(
            names(&page)
                .into_iter()
                .map(|(path, kind)| (path.to_owned(), kind)),
        );
        next = page.next().cloned();
    }
    assert_eq!(next, None, "the walk never ended");
    Ok(found)
}

/// `expected`, as [`all`] answers the files.
fn owned(expected: &[(&str, EntryKind)]) -> Vec<(String, EntryKind)> {
    let each = expected.iter();
    each.map(|(path, kind)| ((*path).to_owned(), *kind))
        .collect()
}

/// The requests of `stand` for a tree, from the request `from` on: those
/// for all below a directory, and those for one directory alone.
fn trees(stand: &Stand, from: usize) -> (usize, usize) {
    let asked = stand.asked();
    let trees = asked.iter().skip(from).filter(|line| {
        line.starts_with("GET /git/trees/") || line.starts_with("GET /repository/tree?")
    });
    let (deep, shallow): (Vec<&String>, Vec<&String>) =
        trees.partition(|line| line.contains("recursive="));
    (deep.len(), shallow.len())
}

#[test]
fn a_deep_walk_names_every_file_below_a_directory_from_the_forges_one_tree() {
    for forge in FORGES {
        let stand = grown(forge);
        let head = stand.head();
        let files = files(&stand);
        let tree = below("tree");
        let walked = driven(files.walk(Place::Below(&tree), Walk::deep(), &Cursor::start()));
        let walked = walked.unwrap().unwrap();
        assert_eq!(names(&walked), DEEP, "{forge:?}");
        assert_eq!(walked.next(), None, "{forge:?}");
        // The forge is asked for the tree, and for no directory of it.
        let (deep, shallow) = trees(&stand, 0);
        assert!(deep >= 1, "{forge:?}");
        assert_eq!(shallow, 0, "{forge:?}");
        // A walk reads, and writes nothing.
        assert_eq!(stand.head(), head, "{forge:?}");
        assert_eq!(stand.strays(), Vec::<String>::new(), "{forge:?}");
    }
}

#[test]
fn a_walk_of_a_directory_alone_names_its_files_and_asks_for_no_tree_below_it() {
    for forge in FORGES {
        let stand = grown(forge);
        let files = files(&stand);
        let tree = below("tree");
        let walked = driven(files.walk(Place::Below(&tree), Walk::shallow(), &Cursor::start()));
        let walked = walked.unwrap().unwrap();
        let expected = [
            ("tree/a.txt", EntryKind::File),
            ("tree/a0", EntryKind::File),
            ("tree/l", EntryKind::Other),
            ("tree/m", EntryKind::Other),
            ("tree/x", EntryKind::File),
        ];
        assert_eq!(names(&walked), expected, "{forge:?}");
        assert_eq!(walked.next(), None, "{forge:?}");
        let (deep, shallow) = trees(&stand, 0);
        assert_eq!(deep, 0, "{forge:?}");
        assert!(shallow >= 1, "{forge:?}");
        assert_eq!(stand.strays(), Vec::<String>::new(), "{forge:?}");
    }
}

#[test]
fn a_walk_goes_on_after_its_own_cursor_and_after_no_other() {
    for forge in FORGES {
        let stand = grown(forge);
        let head = stand.head();
        let files = files(&stand);
        let tree = below("tree");
        let by_two = Walk::deep().by(2);
        let first = driven(files.walk(Place::Below(&tree), by_two, &Cursor::start()));
        let first = first.unwrap().unwrap();
        assert_eq!(names(&first), DEEP.get(..2).unwrap(), "{forge:?}");
        // The cursor names the commit the page was read at, and is bound
        // to the repository, the branch, the root and the directory.
        let given = sealed(&stand, "", "tree", 2, "tree/a/b", &head);
        assert_eq!(first.next(), Some(&given), "{forge:?}");
        let second = driven(files.walk(Place::Below(&tree), by_two, &given));
        let second = second.unwrap().unwrap();
        assert_eq!(names(&second), DEEP.get(2..4).unwrap(), "{forge:?}");
        assert_eq!(
            all(&files, Place::Below(&tree), by_two).unwrap(),
            owned(&DEEP)
        );
        // Each of these is refused before the forge is asked anything.
        let asked = stand.asked().len();
        let text = given.as_str();
        for (strange, why) in [
            (
                Cursor::new(text.replacen("forge", "std", 1)),
                "another kind of implementation's",
            ),
            (
                Cursor::new(text.replacen(".d.2.", ".d.3.", 1)),
                "its count was changed",
            ),
            (Cursor::new("tree/a/b"), "it is no cursor"),
            (
                sealed(&stand, "", "tree", 2, "tree/a/b", ""),
                "it pins no commit",
            ),
            (
                sealed(&stand, "", "tree", 2, "tree/a/b", BRANCH),
                "it pins a branch",
            ),
            (
                sealed(&stand, "", "tree", 2, "tree/a/b", &head.replace('0', "A")),
                "capitals",
            ),
            (
                sealed(&stand, "", "tree", 2, "tree/a/b", &head[1..]),
                "a digit short",
            ),
            (
                sealed(&stand, "", "tree", 2, "tree/a/b", &format!("{head}0")),
                "a digit long",
            ),
            (
                sealed(&stand, "", "tree", 2, "tree/a/b", &head.replace('0', "g")),
                "no digits",
            ),
        ] {
            let refused = driven(files.walk(Place::Below(&tree), by_two, &strange));
            let refused = refused.unwrap_err();
            assert_eq!(
                refused.reason(),
                FilesErrorKind::BadCursor,
                "{forge:?}: {why}"
            );
        }
        // A walk of the directory alone takes no cursor of a deep one.
        let alone = driven(files.walk(Place::Below(&tree), Walk::shallow(), &given));
        assert_eq!(
            alone.unwrap_err().reason(),
            FilesErrorKind::BadCursor,
            "{forge:?}"
        );
        // The place lies below the root too, and the cursor is of `tree`.
        let above = driven(files.walk(Place::Root, by_two, &given));
        assert_eq!(
            above.unwrap_err().reason(),
            FilesErrorKind::BadCursor,
            "{forge:?}"
        );
        // The same directory of another branch, and the same path below
        // another root of this one.
        let other = BranchFiles::new(stand.repository(), "other", &stand).unwrap();
        let other = driven(other.walk(Place::Below(&tree), by_two, &given));
        assert_eq!(
            other.unwrap_err().reason(),
            FilesErrorKind::BadCursor,
            "{forge:?}"
        );
        let rooted = self::files(&stand).below(&below("tree"));
        let rooted = driven(rooted.walk(Place::Root, by_two, &given));
        assert_eq!(
            rooted.unwrap_err().reason(),
            FilesErrorKind::BadCursor,
            "{forge:?}"
        );
        assert_eq!(stand.asked().len(), asked, "{forge:?}");
        // A handle rooted there writes its own, of the path below its root.
        let rooted = self::files(&stand).below(&below("tree"));
        let page = driven(rooted.walk(Place::Root, by_two, &Cursor::start()));
        let page = page.unwrap().unwrap();
        assert_eq!(
            page.next(),
            Some(&sealed(&stand, "tree", "", 2, "a/b", &head)),
            "{forge:?}"
        );
    }
}

#[test]
fn a_walk_is_of_the_commit_its_first_page_was_read_at() {
    for forge in FORGES {
        for walk in [Walk::deep().by(2), Walk::shallow().by(2)] {
            let stand = grown(forge);
            let head = stand.head();
            let tree = below("tree");
            let on = format!("{forge:?} {walk:?}");
            let whole = all(&files(&stand), Place::Below(&tree), walk).unwrap();
            let first = driven(files(&stand).walk(Place::Below(&tree), walk, &Cursor::start()));
            let given = first.unwrap().unwrap().next().cloned().unwrap();
            // Another writer moves the branch on between two pages.
            stand.put("tree/a0a", b"later");
            stand.put("tree/zz", b"later");
            assert_ne!(stand.head(), head, "{on}");
            // A handle that kept nothing reads the next pages at the commit
            // the cursor names, and never asks where the branch is.
            let fresh = files(&stand);
            let asked = stand.asked().len();
            let after = rest(&fresh, Place::Below(&tree), walk, given).unwrap();
            assert_eq!(after, whole.get(2..).unwrap(), "{on}");
            let since = stand.asked();
            let since = since.get(asked..).unwrap();
            assert!(!since.is_empty(), "{on}");
            assert!(
                since.iter().all(|line| line.contains(&head)),
                "{on}: {since:?}"
            );
            // A walk from its start is of the branch as it is by then.
            let later = all(&fresh, Place::Below(&tree), walk).unwrap();
            let later: Vec<&str> = later.iter().map(|(path, _)| path.as_str()).collect();
            assert!(
                later.contains(&"tree/a0a") && later.contains(&"tree/zz"),
                "{on}"
            );
            assert_eq!(stand.strays(), Vec::<String>::new(), "{on}");
        }
    }
}

#[test]
fn a_walk_whose_commit_the_forge_holds_no_more_is_refused_as_expired() {
    for forge in FORGES {
        for walk in [Walk::deep().by(2), Walk::shallow().by(2)] {
            let stand = grown(forge);
            let head = stand.head();
            let tree = below("tree");
            let on = format!("{forge:?} {walk:?}");
            let kept = files(&stand);
            let whole = all(&kept, Place::Below(&tree), walk).unwrap();
            let first = driven(kept.walk(Place::Below(&tree), walk, &Cursor::start()));
            let given = first.unwrap().unwrap().next().cloned().unwrap();
            let rooted = files(&stand).below(&tree);
            let below_root = driven(rooted.walk(Place::Root, walk, &Cursor::start()));
            let below_root = below_root.unwrap().unwrap().next().cloned().unwrap();
            // The branch is set elsewhere, and the forge cleans up.
            stand.put("tree/zz", b"later");
            stand.pruned(&head);
            let fresh = files(&stand);
            let refused = driven(fresh.walk(Place::Below(&tree), walk, &given)).unwrap_err();
            assert_eq!(refused.reason(), FilesErrorKind::Expired, "{on}");
            assert_eq!(refused.path(), "tree", "{on}");
            assert_eq!(refused.detail(), "start the listing again", "{on}");
            // The root of a handle stands whatever it holds, and a page
            // that goes on is still not one of nothing.
            let rooted = files(&stand).below(&tree);
            let refused = driven(rooted.walk(Place::Root, walk, &below_root)).unwrap_err();
            assert_eq!(refused.reason(), FilesErrorKind::Expired, "{on}");
            // The handle that kept the tree goes on by what it kept.
            if walk.is_deep() {
                let after = rest(&kept, Place::Below(&tree), walk, given).unwrap();
                assert_eq!(after, whole.get(2..).unwrap(), "{on}");
            }
            // A walk from its start is of the commit the branch is at.
            assert!(all(&fresh, Place::Below(&tree), walk).is_ok(), "{on}");
            assert_eq!(stand.strays(), Vec::<String>::new(), "{on}");
        }
    }
}

#[test]
fn a_handle_keeps_the_last_tree_it_listed_and_shares_it_with_no_other() {
    for forge in FORGES {
        let stand = grown(forge);
        let files = files(&stand);
        let tree = below("tree");
        let by_two = Walk::deep().by(2);
        let first = driven(files.walk(Place::Below(&tree), by_two, &Cursor::start()));
        let given = first.unwrap().unwrap().next().cloned().unwrap();
        // The pages after the first ask the forge nothing: the commit is
        // in the cursor, and its tree is kept.
        let asked = stand.asked().len();
        let after = rest(&files, Place::Below(&tree), by_two, given.clone()).unwrap();
        assert_eq!(after, owned(DEEP.get(2..).unwrap()), "{forge:?}");
        assert_eq!(stand.asked().len(), asked, "{forge:?}");
        // Another handle of the same branch kept nothing, and lists it.
        let other = self::files(&stand);
        let after = rest(&other, Place::Below(&tree), by_two, given.clone()).unwrap();
        assert_eq!(after, owned(DEEP.get(2..).unwrap()), "{forge:?}");
        let (deep, shallow) = trees(&stand, asked);
        assert!(deep >= 1, "{forge:?}");
        assert_eq!(shallow, 0, "{forge:?}");
        // One tree is kept, the last: that of another directory takes its
        // place, and the first is listed again.
        let asked = stand.asked().len();
        let inner = below("tree/c");
        assert_eq!(all(&files, Place::Below(&inner), by_two).unwrap().len(), 1);
        let listed = stand.asked().len();
        assert!(listed > asked, "{forge:?}");
        rest(&files, Place::Below(&tree), by_two, given).unwrap();
        assert!(stand.asked().len() > listed, "{forge:?}");
        assert_eq!(stand.strays(), Vec::<String>::new(), "{forge:?}");
    }
}

#[test]
fn a_tree_github_cuts_short_is_walked_a_directory_at_a_time_and_whole() {
    let stand = grown(Forge::GitHub);
    let head = stand.head();
    let tree = below("tree");
    // The tree below it has eleven entries: one that is not cut is read
    // as it is answered.
    stand.cutting(11);
    let whole = files(&stand);
    assert_eq!(
        all(&whole, Place::Below(&tree), Walk::deep()).unwrap(),
        owned(&DEEP)
    );
    assert_eq!(trees(&stand, 0), (1, 0));
    // Cut after two, it names `tree/a` and `tree/a.txt` alone: every file
    // is still named, each directory listed for itself.
    stand.cutting(2);
    let files = files(&stand);
    let asked = stand.asked().len();
    assert_eq!(
        all(&files, Place::Below(&tree), Walk::deep()).unwrap(),
        owned(&DEEP)
    );
    assert_eq!(trees(&stand, asked), (1, 4));
    // Page by page it is the same walk, with the same cursor, and a tree
    // that was cut is kept for no page: each asks for it again.
    let by_two = Walk::deep().by(2);
    let asked = stand.asked().len();
    let first = driven(files.walk(Place::Below(&tree), by_two, &Cursor::start()));
    let first = first.unwrap().unwrap();
    assert_eq!(names(&first), DEEP.get(..2).unwrap());
    assert_eq!(
        first.next(),
        Some(&sealed(&stand, "", "tree", 2, "tree/a/b", &head))
    );
    assert_eq!(
        all(&files, Place::Below(&tree), by_two).unwrap(),
        owned(&DEEP)
    );
    assert_eq!(trees(&stand, asked).0, 5);
    assert_eq!(stand.strays(), Vec::<String>::new());
}

#[test]
fn a_commit_that_goes_away_during_a_page_ends_the_walk_as_expired_and_not_short() {
    let stand = grown(Forge::GitHub);
    // Cut, the tree is walked a directory at a time, and the forge lets go
    // of the commit once it has listed the first.
    stand.cutting(2);
    let files = files(&stand);
    let tree = below("tree");
    stand.answering(":tree/c", 404, r#"{"message": "Not Found"}"#);
    let refused = all(&files, Place::Below(&tree), Walk::deep()).unwrap_err();
    assert_eq!(refused.reason(), FilesErrorKind::Expired);
    assert_eq!(refused.path(), "tree");
    assert_eq!(stand.strays(), Vec::<String>::new());
}

#[test]
fn a_walk_is_bound_in_how_deep_it_goes_and_how_many_files_it_names() {
    for (forge, cut) in [
        (Forge::GitHub, None),
        (Forge::GitHub, Some(2)),
        (Forge::GitLab, None),
        (Forge::Forgejo, None),
    ] {
        let stand = grown(forge);
        if let Some(entries) = cut {
            stand.cutting(entries);
        }
        let files = files(&stand);
        let at = below("tree");
        let tree = Place::Below(&at);
        let on = format!("{forge:?} {cut:?}");
        // `tree/c/d` lies two directories below it.
        let deep = all(&files, tree, Walk::deep().within_depth(2)).unwrap_err();
        assert_eq!(deep.reason(), FilesErrorKind::TooDeep, "{on}");
        assert_eq!(
            all(&files, tree, Walk::deep().within_depth(3)).unwrap(),
            owned(&DEEP)
        );
        let many = all(&files, tree, Walk::deep().at_most(3)).unwrap_err();
        assert_eq!(many.reason(), FilesErrorKind::TooLarge, "{on}");
        assert_eq!(
            all(&files, tree, Walk::deep().at_most(7)).unwrap(),
            owned(&DEEP)
        );
        // The bound is on the files of every page together.
        let paged = all(&files, tree, Walk::deep().at_most(6).by(2)).unwrap_err();
        assert_eq!(paged.reason(), FilesErrorKind::TooLarge, "{on}");
    }
}

#[test]
fn a_walk_names_no_marker_and_not_the_guard_of_the_branch() {
    for (forge, cut) in [
        (Forge::GitHub, None),
        (Forge::GitHub, Some(1)),
        (Forge::GitLab, None),
        (Forge::Forgejo, None),
    ] {
        let stand = Stand::new(forge);
        stand.put("made/deep/.gitkeep", b"");
        stand.put(".guard/another", b"");
        if let Some(entries) = cut {
            stand.cutting(entries);
        }
        let files = files(&stand);
        driven(files.write(&below("kept/one"), b"1".to_vec(), Kept::PRIVATE)).unwrap();
        let on = format!("{forge:?} {cut:?}");
        let expected = [
            ("README.md", EntryKind::File),
            ("kept/one", EntryKind::File),
        ];
        assert_eq!(
            all(&files, Place::Root, Walk::deep()).unwrap(),
            owned(&expected),
            "{on}"
        );
        let shallow = [("README.md", EntryKind::File)];
        assert_eq!(
            all(&files, Place::Root, Walk::shallow()).unwrap(),
            owned(&shallow),
            "{on}"
        );
        // Below a directory the guard's name is anyone's, and a path is
        // named from that directory.
        let inside = self::files(&stand).below(&below("made"));
        driven(inside.write(&below(".guard/mine"), b"2".to_vec(), Kept::PRIVATE)).unwrap();
        let mine = [(".guard/mine", EntryKind::File)];
        assert_eq!(
            all(&inside, Place::Root, Walk::deep()).unwrap(),
            owned(&mine),
            "{on}"
        );
        let kept = [
            reason(&inside, Place::Below(&below("deep/.gitkeep"))),
            reason(&files, Place::Below(&below(".guard"))),
            reason(&files, Place::Below(&below("made/.gitkeep/x"))),
        ];
        assert_eq!(kept, [FilesErrorKind::Refused; 3], "{on}");
        assert_eq!(stand.strays(), Vec::<String>::new(), "{on}");
    }
}

/// What a deep walk below `directory` is refused for.
fn reason(files: &BranchFiles<&Stand>, directory: Place<'_>) -> FilesErrorKind {
    all(files, directory, Walk::deep()).unwrap_err().reason()
}

#[test]
fn what_is_no_directory_is_not_walked_and_one_that_is_not_there_is_none() {
    for forge in FORGES {
        for walk in [Walk::deep(), Walk::shallow()] {
            let stand = grown(forge);
            let files = files(&stand);
            let on = format!("{forge:?} {walk:?}");
            for none in ["no/dir", "tree/none", "tree/c/none"] {
                let walked = driven(files.walk(Place::Below(&below(none)), walk, &Cursor::start()));
                assert_eq!(walked.unwrap(), None, "{on} {none}");
            }
            for file in ["tree/a.txt", "tree/a.txt/below", "tree/l", "tree/m"] {
                let walked = driven(files.walk(Place::Below(&below(file)), walk, &Cursor::start()));
                let refused = walked.unwrap_err();
                assert_eq!(refused.reason(), FilesErrorKind::Escaped, "{on} {file}");
            }
            // The root is the caller's: it stands before a file is below it.
            let unmade = self::files(&stand).below(&below("not/yet"));
            let walked = driven(unmade.walk(Place::Root, walk, &Cursor::start()));
            let walked = walked.unwrap().unwrap();
            assert_eq!(walked.found().len(), 0, "{on}");
            assert_eq!(walked.next(), None, "{on}");
            assert_eq!(stand.strays(), Vec::<String>::new(), "{on}");
            // Where the branch is not there, no directory of it is.
            let bare = Stand::without_branch(forge);
            let files = self::files(&bare);
            for place in [Place::Root, Place::Below(&below("tree"))] {
                let walked = driven(files.walk(place, walk, &Cursor::start()));
                assert_eq!(walked.unwrap(), None, "{on}");
            }
        }
    }
}

#[test]
fn a_tree_forgejo_does_not_read_is_never_taken_for_one_with_nothing_in_it() {
    const UNREAD: &str = r#"{"message": "sha not found"}"#;
    let stand = grown(Forge::Forgejo);
    let tree = below("tree");
    let whole = files(&stand);
    let rooted = files(&stand).below(&tree);
    // The directory above names it, so it was not read.
    let walks = [Walk::deep(), Walk::shallow()];
    for walk in walks {
        for (files, place) in [(&whole, Place::Below(&tree)), (&rooted, Place::Root)] {
            stand.answering(":tree?", 400, UNREAD);
            let refused = driven(files.walk(place, walk, &Cursor::start())).unwrap_err();
            assert_eq!(refused.reason(), FilesErrorKind::Refused, "{walk:?}");
            assert!(refused.to_string().contains("sha not found"), "{refused}");
        }
    }
    for (files, place) in [(&whole, Place::Below(&tree)), (&rooted, Place::Root)] {
        stand.answering(":tree?", 400, UNREAD);
        let refused = driven(files.list(place, 64)).unwrap_err();
        assert_eq!(refused.reason(), FilesErrorKind::Refused);
    }
    // Nothing is above the root of the branch, whose commit is there.
    for walk in walks {
        stand.answering("/git/trees/", 400, UNREAD);
        let refused = driven(whole.walk(Place::Root, walk, &Cursor::start())).unwrap_err();
        assert_eq!(refused.reason(), FilesErrorKind::Refused, "{walk:?}");
    }
    // A file in a directory that was not read may be there.
    let held = below("tree/c/d/e");
    stand.answering(":tree/c/d?", 400, UNREAD);
    let refused = driven(whole.exists(&held)).unwrap_err();
    assert_eq!(refused.reason(), FilesErrorKind::Refused);
    assert!(
        refused.to_string().contains("`tree/c/d` is there"),
        "{refused}"
    );
    stand.answering(":tree/c/d?", 400, UNREAD);
    stand.answering(":tree/c?", 400, UNREAD);
    stand.answering(":tree?", 400, UNREAD);
    stand.answering("/git/trees/", 400, UNREAD);
    let refused = driven(whole.exists(&held)).unwrap_err();
    assert_eq!(refused.reason(), FilesErrorKind::Refused);
    assert!(driven(whole.exists(&held)).unwrap());
    // What is not there is still nothing.
    assert!(!driven(whole.exists(&below("none/of/it"))).unwrap());
    let none = below("none");
    let absent = files(&stand).below(&none);
    assert_eq!(driven(whole.list(Place::Below(&none), 8)).unwrap(), None);
    assert_eq!(
        driven(absent.list(Place::Root, 8)).unwrap(),
        Some(Vec::new())
    );
    assert_eq!(stand.strays(), Vec::<String>::new());
}
