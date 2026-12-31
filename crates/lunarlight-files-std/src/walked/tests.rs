use std::path::Path;

use lunarlight_files::{
    Cursor, EntryKind, Files, FilesError, FilesErrorKind, Found, Place, Walk, Walked,
};
use lunarlight_testkit::answered;

use super::{Lists, walked};
use crate::Directory;
use crate::tests::{below, scratch};

/// A tree whose paths sort apart from the names of its directories, with
/// a directory that holds nothing.
fn grown(root: &Path) {
    for file in ["a.txt", "a/b", "a/c", "a/d/e", "a0", "b"] {
        let at = root.join(file);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(at, "x").unwrap();
    }
    std::fs::create_dir_all(root.join("empty")).unwrap();
}

fn path(found: &Found) -> &str {
    found.path().as_str()
}

fn paths(page: &Walked) -> Vec<&str> {
    page.found().iter().map(path).collect()
}

/// One page of the walk of `files` below `at`, the root where it is `.`,
/// by the listing of the platform and by the one that looks before it
/// opens, which answer the same.
fn page(
    files: &Directory,
    at: &str,
    walk: Walk<'_>,
    after: &Cursor,
) -> Result<Option<Walked>, FilesError> {
    let directory = lunarlight_files::Below::or_root(at, lunarlight_files::Names::Any).unwrap();
    let place = Place::from(directory.as_ref());
    let by_platform = files.walk_blocking(place, walk, after);
    let looked = |place: Place<'_>, most: usize| crate::looked::list(files, place, most, &|| ());
    // A refusal is each platform's in its own words, and of one kind.
    let kind = |answer: &Result<Option<Walked>, FilesError>| {
        answer.clone().map_err(|refused| refused.reason())
    };
    let root = files.root().to_string_lossy();
    let by_looking = walked(&root, place, walk, after, &looked);
    assert_eq!(kind(&by_looking), kind(&by_platform), "{at}");
    by_platform
}

fn reason(answer: Result<Option<Walked>, FilesError>) -> FilesErrorKind {
    answer.unwrap_err().reason()
}

#[test]
fn a_walk_names_the_files_below_a_directory_in_the_order_of_their_paths() {
    let dir = scratch("walk");
    grown(dir.path());
    let files = Directory::new(dir.path());
    let start = Cursor::start();
    let all = page(&files, ".", Walk::deep(), &start).unwrap().unwrap();
    assert_eq!(paths(&all), ["a.txt", "a/b", "a/c", "a/d/e", "a0", "b"]);
    assert_eq!(all.next(), None);
    assert!(
        all.found()
            .iter()
            .all(|found| found.kind() == EntryKind::File)
    );
    let alone = page(&files, ".", Walk::shallow(), &start).unwrap().unwrap();
    assert_eq!(paths(&alone), ["a.txt", "a0", "b"]);
    let below_a = page(&files, "a", Walk::deep(), &start).unwrap().unwrap();
    assert_eq!(paths(&below_a), ["a/b", "a/c", "a/d/e"]);
    let in_a = page(&files, "a", Walk::shallow(), &start).unwrap().unwrap();
    assert_eq!(paths(&in_a), ["a/b", "a/c"]);
    assert_eq!(
        page(&files, "empty", Walk::deep(), &start),
        Ok(Some(Walked::new(vec![], None)))
    );
    // The port answers what the blocking call does.
    let ported = answered(Files::walk(&files, Place::Root, Walk::deep(), &start)).unwrap();
    assert_eq!(ported, Ok(Some(all)));
}

#[test]
fn a_walk_goes_on_a_page_at_a_time_after_its_cursor() {
    let dir = scratch("walk-pages");
    grown(dir.path());
    let files = Directory::new(dir.path());
    let walk = Walk::deep().by(2);
    let first = page(&files, ".", walk, &Cursor::start()).unwrap().unwrap();
    assert_eq!(paths(&first), ["a.txt", "a/b"]);
    let next = first.next().unwrap();
    // The sum is of the root's path too, which each run makes anew.
    let (written, _sum) = next.as_str().rsplit_once('.').unwrap();
    assert_eq!(written, "w1.std.d.2.612f62.");
    let second = page(&files, ".", walk, next).unwrap().unwrap();
    assert_eq!(paths(&second), ["a/c", "a/d/e"]);
    let third = page(&files, ".", walk, second.next().unwrap())
        .unwrap()
        .unwrap();
    assert_eq!(paths(&third), ["a0", "b"]);
    assert_eq!(third.next(), None);

    // A cursor of another kind of implementation is refused before any
    // directory is listed.
    let never: Lists<'_> = &|_, _| panic!("a directory was listed for a cursor that is refused");
    let foreign = Cursor::new(next.as_str().replacen("std", "objects", 1));
    assert_eq!(
        reason(walked(&root_of(&files), Place::Root, walk, &foreign, never)),
        FilesErrorKind::BadCursor
    );
    assert_eq!(
        reason(files.walk_blocking(Place::Root, walk, &foreign)),
        FilesErrorKind::BadCursor
    );
    // The cursor itself is read by the walk that looks, of the same root.
    let unread: Lists<'_> = &|_, _| Ok(None);
    assert_eq!(
        walked(&root_of(&files), Place::Root, walk, next, unread),
        Ok(None)
    );
}

fn root_of(files: &Directory) -> String {
    files.root().to_string_lossy().into_owned()
}

#[test]
fn a_cursor_is_taken_by_a_walk_of_the_root_and_the_directory_it_was_made_for() {
    let (dir, other) = (scratch("walk-bound"), scratch("walk-bound-other"));
    grown(dir.path());
    grown(other.path());
    let files = Directory::new(dir.path());
    let walk = Walk::deep().by(1);
    let start = Cursor::start();
    let below_a = page(&files, "a", walk, &start).unwrap().unwrap();
    assert_eq!(paths(&below_a), ["a/b"]);
    let next = below_a.next().unwrap();
    let on = page(&files, "a", walk, next).unwrap().unwrap();
    assert_eq!(paths(&on), ["a/c"]);
    // `a/b` lies below the root too, and the cursor is of `a` alone.
    assert_eq!(
        reason(page(&files, ".", walk, next)),
        FilesErrorKind::BadCursor
    );
    // The same tree at another root is another's.
    let elsewhere = Directory::new(other.path());
    assert_eq!(
        reason(page(&elsewhere, "a", walk, next)),
        FilesErrorKind::BadCursor
    );
    let never: Lists<'_> = &|_, _| panic!("a directory was listed for a cursor that is refused");
    assert_eq!(
        reason(walked("", Place::Root, walk, next, never)),
        FilesErrorKind::BadCursor
    );
}

#[test]
fn a_walk_is_of_a_directory_that_is_there() {
    let dir = scratch("walk-there");
    grown(dir.path());
    let files = Directory::new(dir.path());
    let start = Cursor::start();
    for absent in ["absent", "absent/deeper", "a/absent"] {
        assert_eq!(
            page(&files, absent, Walk::deep(), &start),
            Ok(None),
            "{absent}"
        );
    }
    for file in ["a.txt", "a/b", "a/b/below"] {
        assert_eq!(
            reason(page(&files, file, Walk::deep(), &start)),
            FilesErrorKind::Escaped,
            "{file}"
        );
    }
    let rootless = Directory::new(dir.path().join("absent"));
    assert_eq!(page(&rootless, ".", Walk::deep(), &start), Ok(None));
}

#[test]
fn a_walk_goes_no_deeper_and_reads_no_more_than_it_is_bound_to() {
    let dir = scratch("walk-bounds");
    grown(dir.path());
    let files = Directory::new(dir.path());
    let start = Cursor::start();
    let too_deep = page(&files, ".", Walk::deep().within_depth(2), &start).unwrap_err();
    assert_eq!(too_deep, FilesError::too_deep(&below("a/d"), 2));
    let deep_enough = page(&files, ".", Walk::deep().within_depth(3), &start);
    assert_eq!(deep_enough.unwrap().unwrap().found().len(), 6);

    // One file more than it names in all.
    let most = |most: usize| page(&files, ".", Walk::deep().at_most(most), &start);
    assert_eq!(most(5), Err(FilesError::too_many(Place::Root, 5)));
    assert_eq!(most(6).unwrap().unwrap().found().len(), 6);
    // More names than it reads, twice as many as it names files: the
    // root's five leave room for one, and `a` holds three. The bound is
    // the walk's, said of the directory walked.
    assert_eq!(most(3), Err(FilesError::too_many(Place::Root, 3)));
    let a = below("a");
    assert_eq!(
        page(&files, "a", Walk::deep().at_most(1), &start),
        Err(FilesError::too_many(Place::Below(&a), 1))
    );
}

#[test]
fn what_a_listing_refuses_refuses_the_walk_in_its_words() {
    let full: Lists<'_> = &|place, _| {
        Err(FilesError::at(
            FilesErrorKind::Refused,
            place,
            "the disk is gone",
        ))
    };
    let refused = walked("/srv", Place::Root, Walk::deep(), &Cursor::start(), full).unwrap_err();
    assert_eq!(
        refused,
        FilesError::at(FilesErrorKind::Refused, Place::Root, "the disk is gone")
    );
}

#[cfg(unix)]
#[test]
fn a_link_is_named_as_what_it_is_and_nothing_is_read_through_it() {
    use std::os::unix::fs::symlink;

    use crate::tests::{project, untouched};

    let (_dir, root, elsewhere) = project("walk-links");
    symlink(&elsewhere, root.join("linked")).unwrap();
    symlink(elsewhere.join("kept.json"), root.join("a-pointer")).unwrap();
    symlink(root.join("config"), root.join("config-again")).unwrap();
    let pipe = std::process::Command::new("mkfifo")
        .arg(root.join("pipe"))
        .status()
        .unwrap();
    assert!(pipe.success());
    let files = Directory::new(&root);
    let start = Cursor::start();
    let all = page(&files, ".", Walk::deep(), &start).unwrap().unwrap();
    let named: Vec<(&str, EntryKind)> = all
        .found()
        .iter()
        .map(|found| (found.path().as_str(), found.kind()))
        .collect();
    assert_eq!(
        named,
        [
            ("a-pointer", EntryKind::Other),
            ("config-again", EntryKind::Other),
            ("config/kept.json", EntryKind::File),
            ("linked", EntryKind::Other),
            ("pipe", EntryKind::Other),
        ]
    );
    // A link is no directory to walk, whatever it points at.
    for linked in ["linked", "config-again"] {
        assert_eq!(
            reason(page(&files, linked, Walk::deep(), &start)),
            FilesErrorKind::Escaped,
            "{linked}"
        );
    }
    assert!(untouched(&elsewhere));
}
