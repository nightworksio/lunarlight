//! A walk of a tree, one directory listed at a time.

use std::collections::BTreeMap;

use super::*;

/// A tree of directories, each by its path with what it holds, and the
/// directories a walk listed.
struct Tree {
    held: BTreeMap<&'static str, Vec<Entry>>,
    listed: Vec<String>,
}

impl Tree {
    fn new(held: &[(&'static str, &[Entry])]) -> Self {
        Self {
            held: held
                .iter()
                .map(|(at, holds)| (*at, holds.to_vec()))
                .collect(),
            listed: Vec::new(),
        }
    }

    /// The page of a walk of `listing` through the tree.
    fn walked(&mut self, listing: Listing<'_>) -> Result<Option<Walked>, FilesError> {
        let mut descent = Descent::new(listing);
        while let Some(asked) = descent.wanted() {
            let place = asked.place().as_str().to_owned();
            let entries = self.held.get(place.as_str()).cloned();
            self.listed.push(place);
            descent.listed(asked, entries)?;
        }
        Ok(descent.finish())
    }
}

/// A tree whose paths sort apart from the names of its directories.
fn tree() -> Tree {
    Tree::new(&[
        (
            ".",
            &[
                directory("a"),
                file("a.txt"),
                file("a0"),
                directory("empty"),
                directory("gone"),
                Entry::new("link", EntryKind::Other),
                file("no\\path"),
                directory("no\\way"),
            ],
        ),
        ("a", &[file("c"), directory("d"), file("b")]),
        ("a/d", &[file("e")]),
        ("empty", &[]),
        ("no\\way", &[file("never")]),
    ])
}

#[test]
fn a_descent_names_the_files_in_the_order_of_their_paths() {
    let mut tree = tree();
    let walked = tree.walked(fresh(Walk::deep())).unwrap().unwrap();
    assert_eq!(
        named(&walked),
        [
            ("a.txt", true),
            ("a/b", true),
            ("a/c", true),
            ("a/d/e", true),
            ("a0", true),
            ("link", false)
        ]
    );
    assert_eq!(walked.next(), None);
    // A directory taken away since it was named holds nothing, and one
    // whose name no path holds is not asked for.
    assert_eq!(tree.listed, [".", "a", "a/d", "empty", "gone"]);
}

#[test]
fn a_descent_lists_no_directory_the_walk_passes_over() {
    let mut tree = tree();
    let walked = tree.walked(fresh(Walk::deep().passing_over(&["d", "empty"])));
    let walked = walked.unwrap().unwrap();
    assert_eq!(paths(&walked), ["a.txt", "a/b", "a/c", "a0", "link"]);
    assert_eq!(tree.listed, [".", "a", "gone"]);
}

#[test]
fn a_descent_of_the_directory_alone_lists_no_other() {
    let mut tree = tree();
    let walked = tree.walked(fresh(Walk::shallow())).unwrap().unwrap();
    assert_eq!(paths(&walked), ["a.txt", "a0", "link"]);
    assert_eq!(tree.listed, ["."]);
}

#[test]
fn a_descent_goes_on_where_the_page_before_stopped() {
    let walk = Walk::deep().by(2);
    let mut tree = tree();
    let first = tree.walked(fresh(walk)).unwrap().unwrap();
    assert_eq!(paths(&first), ["a.txt", "a/b"]);
    // The page was full before `a/d` was met, and nothing after is listed.
    assert_eq!(tree.listed, [".", "a"]);
    let mut pages = vec![first];
    for _ in 0..3 {
        let Some(next) = pages.last().and_then(Walked::next).cloned() else {
            break;
        };
        let listing = Listing::resumed("std", ROOT, Place::Root, walk, &next).unwrap();
        let mut tree = self::tree();
        pages.push(tree.walked(listing).unwrap().unwrap());
        if pages.len() == 3 {
            // The place is below `a/d`, which may hold more after it.
            assert_eq!(tree.listed, [".", "a", "a/d", "empty", "gone"]);
        }
    }
    let all: Vec<Vec<&str>> = pages.iter().map(paths).collect();
    assert_eq!(
        all,
        [
            vec!["a.txt", "a/b"],
            vec!["a/c", "a/d/e"],
            vec!["a0", "link"]
        ]
    );
    assert_eq!(pages.last().unwrap().next(), None);
    // Every path below `a` sorts before `a0`, so `a` is not listed again.
    let after = fresh(walk).sealed(4, "a0", "");
    let listing = Listing::resumed("std", ROOT, Place::Root, walk, &after).unwrap();
    let mut tree = self::tree();
    let last = tree.walked(listing).unwrap().unwrap();
    assert_eq!(paths(&last), ["link"]);
    assert_eq!(tree.listed, [".", "empty", "gone"]);
}

#[test]
fn a_descent_below_a_directory_names_each_path_from_the_root() {
    let a = below("a");
    let listing = Listing::resumed(
        "std",
        ROOT,
        Place::Below(&a),
        Walk::deep(),
        &Cursor::start(),
    )
    .unwrap();
    let mut tree = tree();
    let walked = tree.walked(listing).unwrap().unwrap();
    assert_eq!(paths(&walked), ["a/b", "a/c", "a/d/e"]);
    assert_eq!(tree.listed, ["a", "a/d"]);
}

#[test]
fn a_descent_of_a_directory_that_is_not_there_is_no_listing() {
    let absent = below("absent");
    let listing = Listing::resumed(
        "std",
        ROOT,
        Place::Below(&absent),
        Walk::deep(),
        &Cursor::start(),
    )
    .unwrap();
    assert_eq!(tree().walked(listing), Ok(None));
    let empty = below("empty");
    let listing = Listing::resumed(
        "std",
        ROOT,
        Place::Below(&empty),
        Walk::deep(),
        &Cursor::start(),
    )
    .unwrap();
    assert_eq!(
        tree().walked(listing),
        Ok(Some(Walked::new(Vec::new(), None)))
    );
}

#[test]
fn a_descent_refuses_a_directory_as_deep_as_it_goes() {
    let mut tree = tree();
    let refused = tree.walked(fresh(Walk::deep().within_depth(2)));
    assert_eq!(refused, Err(FilesError::too_deep(&below("a/d"), 2)));
    assert_eq!(tree.listed, [".", "a"]);
    let whole = self::tree().walked(fresh(Walk::deep().within_depth(3)));
    assert_eq!(whole.unwrap().unwrap().found().len(), 6);
}

#[test]
fn a_descent_reads_no_more_names_than_the_listing_takes() {
    // The root holds eight names, `a` three and `a/d` one: twelve, of
    // which six are files a walk names. It reads twice as many names as
    // it names files.
    let walk = |most: usize| Walk::deep().at_most(most);
    let mut tree = tree();
    assert_eq!(
        tree.walked(fresh(walk(3))),
        Err(FilesError::too_many(Place::Root, 3))
    );
    assert_eq!(tree.listed, ["."]);
    // The root's eight are as many as it reads, and leave no room.
    let mut tree = self::tree();
    assert_eq!(
        tree.walked(fresh(walk(4))),
        Err(FilesError::too_many(Place::Root, 4))
    );
    assert_eq!(tree.listed, [".", "a"]);
    let mut tree = self::tree();
    assert_eq!(
        tree.walked(fresh(walk(5))),
        Err(FilesError::too_many(Place::Root, 5))
    );
    assert_eq!(tree.listed, [".", "a"]);
    // As many files as it names, and as many names as it reads.
    let whole = self::tree().walked(fresh(walk(6))).unwrap().unwrap();
    assert_eq!(whole.found().len(), 6);
}

#[test]
fn a_descent_tells_the_room_left_and_asks_for_each_directory_once() {
    let mut descent = Descent::new(fresh(Walk::deep().at_most(9)));
    assert_eq!(descent.room(), 18);
    let top = descent.wanted().unwrap();
    assert_eq!(top.place(), Place::Root);
    assert!(descent.wanted().is_none());
    descent
        .listed(top, Some(vec![directory("a"), file("b")]))
        .unwrap();
    assert_eq!(descent.room(), 16);
    let a = descent.wanted().unwrap();
    assert_eq!(a.place().as_str(), "a");
    assert!(descent.wanted().is_none());
    descent.listed(a, Some(vec![file("c")])).unwrap();
    assert_eq!(descent.room(), 15);
    let most = Descent::new(fresh(Walk::deep().at_most(usize::MAX)));
    assert_eq!(most.room(), usize::MAX);
    assert!(descent.wanted().is_none());
    let walked = descent.finish().unwrap();
    assert_eq!(paths(&walked), ["a/c", "b"]);
}
