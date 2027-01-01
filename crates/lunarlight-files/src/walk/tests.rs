use std::collections::BTreeMap;

use super::*;
use crate::FilesErrorKind;

fn below(path: &str) -> Below {
    Below::new(path).unwrap()
}

/// What the listings here name their root by.
const ROOT: &str = "/srv/kept";

/// A page of a listing of the root by `std`, from its start.
fn fresh(walk: Walk<'static>) -> Listing<'static> {
    Listing::resumed("std", ROOT, Place::Root, walk, &Cursor::start()).unwrap()
}

/// The paths a page names, each with whether it is a plain file.
fn named(walked: &Walked) -> Vec<(&str, bool)> {
    walked
        .found()
        .iter()
        .map(|found| (found.path().as_str(), found.kind() == EntryKind::File))
        .collect()
}

/// The paths a page names.
fn paths(walked: &Walked) -> Vec<&str> {
    named(walked).into_iter().map(|(path, _)| path).collect()
}

fn file(name: &str) -> Entry {
    Entry::new(name, EntryKind::File)
}

fn directory(name: &str) -> Entry {
    Entry::new(name, EntryKind::Directory)
}

#[test]
fn a_walk_goes_deep_or_not_within_its_bounds() {
    let deep = Walk::deep();
    assert!(deep.is_deep());
    assert_eq!(
        (deep.depth(), deep.most(), deep.page()),
        (Walk::DEPTH, Walk::MOST, Walk::PAGE)
    );
    assert_eq!((Walk::DEPTH, Walk::MOST, Walk::PAGE), (32, 10_000, 1_000));
    let shallow = Walk::shallow();
    assert!(!shallow.is_deep());
    assert_eq!(
        (shallow.depth(), shallow.most(), shallow.page()),
        (1, Walk::MOST, Walk::PAGE)
    );
    assert_eq!(shallow.within_depth(5).depth(), 1);
    assert_eq!(deep.within_depth(5).depth(), 5);
    assert_eq!(deep.within_depth(1).depth(), 1);
    assert_eq!(deep.within_depth(0).depth(), 1);
    assert_eq!(deep.at_most(7).most(), 7);
    assert_eq!(deep.at_most(0).most(), 0);
    assert_eq!(deep.by(7).page(), 7);
    assert_eq!(deep.by(1).page(), 1);
    assert_eq!(deep.by(0).page(), 1);
    assert_eq!(
        deep.by(7).within_depth(2).at_most(3),
        deep.at_most(3).within_depth(2).by(7)
    );
    assert_ne!(deep, shallow);
}

#[test]
fn a_cursor_is_text_and_the_start_is_none() {
    assert!(Cursor::start().is_start());
    assert_eq!(Cursor::start(), Cursor::default());
    assert_eq!(Cursor::start().as_str(), "");
    let handed = Cursor::new("w1.std.d.0.61.00");
    assert!(!handed.is_start());
    assert_eq!(handed.as_str(), "w1.std.d.0.61.00");
    assert_eq!(handed.to_string(), "w1.std.d.0.61.00");
}

#[test]
fn what_is_found_is_a_path_and_what_stands_at_it() {
    let found = Found::new(below("a/b"), EntryKind::Other);
    assert_eq!(found.path().as_str(), "a/b");
    assert_eq!(found.kind(), EntryKind::Other);
    assert_eq!(found.clone().into_path(), below("a/b"));
    let next = Cursor::new("next");
    let walked = Walked::new(vec![found.clone()], Some(next.clone()));
    assert_eq!(walked.found(), std::slice::from_ref(&found));
    assert_eq!(walked.next(), Some(&next));
    assert_eq!(walked.into_parts(), (vec![found], Some(next)));
    assert_eq!(Walked::new(Vec::new(), None).next(), None);
}

#[test]
fn a_cursor_writes_who_made_it_how_deep_how_many_and_where() {
    let listing = fresh(Walk::deep());
    assert_eq!(
        listing.sealed(0, "a/b", "").as_str(),
        "w1.std.d.0.612f62..fa3e52772e875a8a"
    );
    let mut counted = fresh(Walk::shallow());
    assert!(counted.is_empty());
    assert_eq!(counted.offer("a", EntryKind::File), Ok(true));
    assert!(!counted.is_empty());
    assert_eq!(
        counted.paused().next().unwrap().as_str(),
        "w1.std.s.1.61..fdae80586ec3833c"
    );
    let state = below("state");
    let objects = Listing::resumed(
        "objects",
        "notes",
        Place::Below(&state),
        Walk::deep(),
        &Cursor::start(),
    )
    .unwrap();
    assert_eq!(
        objects.sealed(3, "state/kept.json", "").as_str(),
        "w1.objects.d.3.73746174652f6b6570742e6a736f6e..45d509a79062635e"
    );
}

#[test]
fn a_page_says_where_its_directory_s_paths_begin() {
    let state = below("state/kept");
    let listing = Listing::resumed(
        "std",
        ROOT,
        Place::Below(&state),
        Walk::deep(),
        &Cursor::start(),
    )
    .unwrap();
    assert_eq!(listing.prefix(), "state/kept/");
    assert_eq!(listing.directory(), Place::Below(&state));
    assert_eq!(listing.walk(), Walk::deep());
    assert_eq!(listing.after(), None);
    assert_eq!(fresh(Walk::deep()).prefix(), "");
    assert_eq!(fresh(Walk::deep()).directory(), Place::Root);
}

#[test]
fn a_page_goes_on_after_the_place_and_the_count_its_cursor_names() {
    let mut first = fresh(Walk::deep().at_most(3));
    for path in ["a", "b"] {
        assert_eq!(first.offer(path, EntryKind::File), Ok(true));
    }
    let (found, next) = first.paused().into_parts();
    assert_eq!(found.len(), 2);
    let next = next.unwrap();
    assert_eq!(next.as_str(), FIRST_TWO);
    let mut second =
        Listing::resumed("std", ROOT, Place::Root, Walk::deep().at_most(3), &next).unwrap();
    assert_eq!(second.after(), Some("b"));
    // What the pages before named is passed over, and not counted again.
    for path in ["a", "b"] {
        assert_eq!(second.offer(path, EntryKind::File), Ok(true));
    }
    assert_eq!(second.offer("c", EntryKind::File), Ok(true));
    // The count goes on from the two the first page named.
    assert_eq!(
        second.offer("d", EntryKind::File),
        Err(FilesError::too_many(Place::Root, 3))
    );
    assert_eq!(paths(&second.ended()), ["c"]);
}

/// The cursor after `a` and `b`, the two files a listing by `std` of the
/// root named.
const FIRST_TWO: &str = "w1.std.d.2.62..f9fc27e04b792d4d";

#[test]
fn a_page_takes_as_many_files_as_it_names_and_no_more() {
    let mut listing = fresh(Walk::deep().by(2));
    assert_eq!(listing.offer("a", EntryKind::File), Ok(true));
    assert_eq!(listing.offer("b", EntryKind::Other), Ok(true));
    assert_eq!(listing.offer("c", EntryKind::File), Ok(false));
    let walked = listing.paused();
    assert_eq!(named(&walked), [("a", true), ("b", false)]);
    assert_eq!(walked.next().unwrap().as_str(), FIRST_TWO);
}

#[test]
fn a_full_page_is_told_before_a_listing_too_large() {
    // The page is full and the listing at its bound: what is one more is
    // the next page's to refuse.
    let mut listing = fresh(Walk::deep().by(1).at_most(1));
    assert_eq!(listing.offer("a", EntryKind::File), Ok(true));
    assert_eq!(listing.offer("b", EntryKind::File), Ok(false));
    let mut bounded = fresh(Walk::deep().by(2).at_most(1));
    assert_eq!(bounded.offer("a", EntryKind::File), Ok(true));
    assert_eq!(
        bounded.offer("b", EntryKind::File),
        Err(FilesError::too_many(Place::Root, 1))
    );
    let mut none = fresh(Walk::deep().at_most(0));
    assert_eq!(
        none.offer("a", EntryKind::File),
        Err(FilesError::too_many(Place::Root, 0))
    );
}

#[test]
fn a_name_no_path_holds_is_left_out() {
    let mut listing = fresh(Walk::deep());
    for left in ["a//b", "a\\b", "../a", "a/./b", "a/", "/a", "", "a\0b"] {
        assert_eq!(listing.offer(left, EntryKind::File), Ok(true), "{left}");
        assert_eq!(listing.enter(left), Ok(None), "{left}");
    }
    assert_eq!(listing.ended().found(), Vec::<Found>::new());
}

#[test]
fn a_file_deeper_than_the_listing_goes_is_refused_or_passed_over() {
    let state = below("state");
    let place = Place::Below(&state);
    let walk = Walk::deep().within_depth(2);
    let mut deep = Listing::resumed("std", ROOT, place, walk, &Cursor::start()).unwrap();
    assert_eq!(deep.offer("state/a/b", EntryKind::File), Ok(true));
    assert_eq!(
        deep.offer("state/a/b/c", EntryKind::File),
        Err(FilesError::too_deep(&below("state/a/b/c"), 2))
    );
    assert_eq!(paths(&deep.ended()), ["state/a/b"]);
    let mut shallow =
        Listing::resumed("std", ROOT, place, Walk::shallow(), &Cursor::start()).unwrap();
    assert_eq!(shallow.offer("state/a", EntryKind::File), Ok(true));
    assert_eq!(shallow.offer("state/a/b", EntryKind::File), Ok(true));
    // What is not below the directory is no file of its listing: the
    // directory itself, one beside it, and one that only begins as it does.
    for beside in ["state", "other/a", "stat", "states/a"] {
        assert_eq!(shallow.offer(beside, EntryKind::File), Ok(true), "{beside}");
        assert_eq!(shallow.enter(beside), Ok(None), "{beside}");
    }
    assert_eq!(paths(&shallow.ended()), ["state/a"]);
}

#[test]
fn a_directory_is_gone_into_within_the_depth_and_where_not_all_of_it_was_named() {
    let state = below("state");
    let place = Place::Below(&state);
    let walk = Walk::deep().within_depth(2);
    let fresh = Listing::resumed("std", ROOT, place, walk, &Cursor::start()).unwrap();
    assert_eq!(fresh.enter("state/a"), Ok(Some(below("state/a"))));
    assert_eq!(
        fresh.enter("state/a/b"),
        Err(FilesError::too_deep(&below("state/a/b"), 2))
    );
    let after = fresh.sealed(1, "state/m/kept", "");
    let resumed = Listing::resumed("std", ROOT, place, walk, &after).unwrap();
    // Every path below `state/a` sorts before the place, and so does every
    // one below `state/m.d`, as `.` is before `/`.
    assert_eq!(resumed.enter("state/a"), Ok(None));
    assert_eq!(resumed.enter("state/m.d"), Ok(None));
    // A directory all of which was named is not held to the depth again.
    assert_eq!(resumed.enter("state/a/b"), Ok(None));
    // The place is below `state/m`, which may hold more after it.
    assert_eq!(resumed.enter("state/m"), Ok(Some(below("state/m"))));
    assert_eq!(resumed.enter("state/n"), Ok(Some(below("state/n"))));
    // A directory named as the place itself holds every path after it.
    let at = fresh.sealed(1, "state/m", "");
    let beside = Listing::resumed("std", ROOT, place, walk, &at).unwrap();
    assert_eq!(beside.enter("state/m"), Ok(Some(below("state/m"))));
}

#[test]
fn a_page_with_no_file_on_it_goes_on_from_nowhere() {
    let empty = fresh(Walk::deep()).paused();
    assert_eq!(empty, Walked::new(Vec::new(), None));
}

#[test]
fn every_name_at_hand_is_cut_into_pages_in_the_order_of_the_paths() {
    let entries = || {
        vec![
            file("a0"),
            directory("a"),
            file("a/c"),
            Entry::new("a/b", EntryKind::Other),
            file("a.txt"),
            directory("a/d"),
            file("a/d/e"),
            file("no\\path"),
        ]
    };
    let all = fresh(Walk::deep()).cut(entries()).unwrap();
    assert_eq!(
        named(&all),
        [
            ("a.txt", true),
            ("a/b", false),
            ("a/c", true),
            ("a/d/e", true),
            ("a0", true)
        ]
    );
    assert_eq!(all.next(), None);
    let walk = Walk::deep().by(2);
    let first = fresh(walk).cut(entries()).unwrap();
    assert_eq!(paths(&first), ["a.txt", "a/b"]);
    let second = Listing::resumed("std", ROOT, Place::Root, walk, first.next().unwrap())
        .unwrap()
        .cut(entries())
        .unwrap();
    assert_eq!(paths(&second), ["a/c", "a/d/e"]);
    let third = Listing::resumed("std", ROOT, Place::Root, walk, second.next().unwrap())
        .unwrap()
        .cut(entries())
        .unwrap();
    assert_eq!(paths(&third), ["a0"]);
    assert_eq!(third.next(), None);
    let alone = fresh(Walk::shallow()).cut(entries()).unwrap();
    assert_eq!(paths(&alone), ["a.txt", "a0"]);
}

#[test]
fn a_cut_refuses_a_directory_too_deep_where_its_path_sorts() {
    let entries = || vec![file("a"), directory("b"), directory("b/c"), file("d")];
    let walk = Walk::deep().within_depth(1);
    assert_eq!(
        fresh(walk).cut(entries()),
        Err(FilesError::too_deep(&below("b"), 1))
    );
    // The page is full before the directory is met.
    let first = fresh(walk.by(1)).cut(vec![file("a"), file("a0"), directory("b")]);
    assert_eq!(paths(&first.unwrap()), ["a"]);
    // A listing of the directory alone goes below none, so none is too deep.
    let alone = fresh(Walk::shallow()).cut(entries()).unwrap();
    assert_eq!(paths(&alone), ["a", "d"]);
    let deeper = fresh(Walk::deep().within_depth(2)).cut(entries());
    assert_eq!(
        deeper,
        Err(FilesError::too_deep(&below("b/c"), 2)),
        "a directory two levels down is as deep as the listing goes"
    );
}

/// The names a walk of a project passes over.
const PASSED: &[&str] = &["node_modules", ".git"];

#[test]
fn a_walk_passes_over_the_directories_it_names_and_keeps_its_bounds() {
    let walk = Walk::deep().within_depth(3).at_most(4).by(5);
    let passing = walk.passing_over(PASSED);
    assert_eq!(passing.passed_over(), PASSED);
    assert_eq!(Walk::deep().passed_over(), &[] as &[&str]);
    assert_eq!(
        (
            passing.is_deep(),
            passing.depth(),
            passing.most(),
            passing.page()
        ),
        (true, 3, 4, 5)
    );
    assert!(!Walk::shallow().passing_over(PASSED).is_deep());
}

#[test]
fn a_cut_names_nothing_in_a_directory_passed_over_and_finds_none_of_it_too_deep() {
    let entries = || {
        vec![
            file("a"),
            directory("node_modules"),
            file("node_modules/x"),
            directory("node_modules/deep/er"),
            file("node_modules/deep/er/y"),
            directory("src"),
            file("src/node_modules"),
            directory("src/lib"),
            directory("src/lib/.git"),
            file("src/lib/.git/HEAD"),
            file("src/lib/kept"),
        ]
    };
    let walk = Walk::deep().within_depth(3);
    let passing = fresh(walk.passing_over(PASSED)).cut(entries()).unwrap();
    // A file of a name passed over is named as any other.
    assert_eq!(paths(&passing), ["a", "src/lib/kept", "src/node_modules"]);
    assert_eq!(
        fresh(walk).cut(entries()),
        Err(FilesError::too_deep(&below("node_modules/deep/er"), 3))
    );
    // The directory listed is gone into whatever its name.
    let listed = below("node_modules");
    let inside = Listing::resumed(
        "std",
        ROOT,
        Place::Below(&listed),
        Walk::deep().passing_over(PASSED),
        &Cursor::start(),
    );
    let inside = inside.unwrap().cut(entries()).unwrap();
    assert_eq!(paths(&inside), ["node_modules/deep/er/y", "node_modules/x"]);
}

#[test]
fn a_cursor_is_taken_only_by_a_walk_that_passes_over_the_same_names() {
    let walk = Walk::deep().by(1);
    let entries = || vec![file("a"), file("b")];
    let first = fresh(walk.passing_over(PASSED)).cut(entries()).unwrap();
    let next = first.next().unwrap().clone();
    // The names in another order, or one of them named twice, are the same.
    for same in [
        &[".git", "node_modules"][..],
        &[".git", "node_modules", ".git"],
    ] {
        let again = Listing::resumed("std", ROOT, Place::Root, walk.passing_over(same), &next);
        assert_eq!(again.unwrap().after(), Some("a"), "{same:?}");
    }
    for other in [&[][..], &[".git"], &["node_modules", ".git", "vendor"]] {
        let refused = Listing::resumed("std", ROOT, Place::Root, walk.passing_over(other), &next);
        assert_eq!(
            refused.unwrap_err().reason(),
            FilesErrorKind::BadCursor,
            "{other:?}"
        );
    }
    // A walk that passes over none writes the cursor of one with no names.
    let plain = fresh(walk).cut(entries()).unwrap();
    let none = fresh(walk.passing_over(&[])).cut(entries()).unwrap();
    assert_eq!(plain.next(), none.next());
    assert_ne!(plain.next(), Some(&next));
}

#[test]
fn a_rule_passes_over_directories_beside_the_names() {
    let entries = || {
        vec![
            directory(".git"),
            file(".git/HEAD"),
            file(".env"),
            directory("node_modules"),
            file("node_modules/x"),
            directory("src"),
            directory("src/.cache"),
            directory("src/.cache/deep"),
            file("src/.cache/deep/y"),
            file("src/.hidden"),
            file("src/app"),
        ]
    };
    let walk = Walk::deep().within_depth(3);
    let dotted = walk.passing_over_by(PassingRule::DOTTED);
    let named = dotted.passing_over(&["vendor"]);
    assert_eq!(named.passing_over_none(), walk);
    assert_eq!(walk.passed_over_by(), None);
    assert_eq!(dotted.passed_over_by(), Some(PassingRule::DOTTED));
    assert_eq!((dotted.depth(), dotted.passed_over().len()), (3, 0));
    // A file that starts with a dot is named as any other.
    let named = fresh(dotted).cut(entries()).unwrap();
    assert_eq!(
        paths(&named),
        [".env", "node_modules/x", "src/.hidden", "src/app"]
    );
    for both in [
        dotted.passing_over(PASSED),
        walk.passing_over(PASSED)
            .passing_over_by(PassingRule::DOTTED),
    ] {
        let named = fresh(both).cut(entries()).unwrap();
        assert_eq!(paths(&named), [".env", "src/.hidden", "src/app"]);
    }
    assert_eq!(
        fresh(walk).cut(entries()),
        Err(FilesError::too_deep(&below("src/.cache/deep"), 3))
    );
    // The directory listed is gone into whatever its name.
    let listed = below("src/.cache");
    let inside = Listing::resumed("std", ROOT, Place::Below(&listed), dotted, &Cursor::start());
    let inside = inside.unwrap().cut(entries()).unwrap();
    assert_eq!(paths(&inside), ["src/.cache/deep/y"]);
}

#[test]
fn a_rule_is_known_by_its_name() {
    let long = PassingRule::new("long", &|name| name.len() > 3);
    assert_eq!(long.name(), "long");
    assert!(long.passes_over("long") && !long.passes_over("lon"));
    assert!(PassingRule::DOTTED.passes_over(".a") && !PassingRule::DOTTED.passes_over("a."));
    assert_eq!(long, PassingRule::new("long", &|_| false));
    assert_ne!(long, PassingRule::new("short", &|name| name.len() > 3));
    assert_eq!(format!("{long:?}"), "PassingRule(\"long\")");
    let hashed = |rule: PassingRule<'_>| {
        let mut state = std::hash::DefaultHasher::new();
        rule.hash(&mut state);
        state.finish()
    };
    assert_eq!(hashed(long), hashed(PassingRule::new("long", &|_| false)));
    assert_ne!(hashed(long), hashed(PassingRule::DOTTED));
}

#[test]
fn a_cursor_is_taken_only_by_a_walk_with_the_same_rule() {
    let walk = Walk::deep().by(1).passing_over(PASSED);
    let entries = || vec![file("a"), file("b")];
    let ruled = walk.passing_over_by(PassingRule::DOTTED);
    let first = fresh(ruled).cut(entries()).unwrap();
    let next = first.next().unwrap().clone();
    let taken = |walk: Walk<'_>| {
        Listing::resumed("std", ROOT, Place::Root, walk, &next)
            .map(|listing| listing.after().map(str::to_owned))
            .map_err(|refused| refused.reason())
    };
    assert_eq!(taken(ruled), Ok(Some("a".to_owned())));
    let other = PassingRule::new("other", &|name| name.starts_with('.'));
    // A directory named as the rule is no rule.
    let named = &["node_modules", ".git", "dotted"];
    for refused in [
        walk,
        walk.passing_over_by(other),
        walk.passing_over(named),
        ruled.passing_over(&[]),
    ] {
        assert_eq!(
            taken(refused),
            Err(FilesErrorKind::BadCursor),
            "{refused:?}"
        );
    }
}

/// A cursor a listing of `state` by `std` reads, deep within two levels.
fn read(text: &str) -> Result<Option<String>, FilesErrorKind> {
    let state = below("state");
    let walk = Walk::deep().within_depth(2);
    Listing::resumed("std", ROOT, Place::Below(&state), walk, &Cursor::new(text))
        .map(|listing| listing.after().map(str::to_owned))
        .map_err(|refused| {
            assert_eq!(refused.path(), "state");
            assert_eq!(refused.detail(), "");
            refused.reason()
        })
}

/// The cursor `adapter` writes for `place` after `count` files of a
/// listing of `state`, deep or not.
fn written(adapter: &'static str, walk: Walk, count: usize, place: &str) -> String {
    let state = below("state");
    written_at(adapter, ROOT, Place::Below(&state), walk, count, place)
}

/// The cursor `adapter` writes for `place` after `count` files of a
/// listing of `directory` below `root`.
fn written_at(
    adapter: &'static str,
    root: &str,
    directory: Place<'_>,
    walk: Walk<'_>,
    count: usize,
    place: &str,
) -> String {
    let listing = Listing::resumed(adapter, root, directory, walk, &Cursor::start()).unwrap();
    listing.sealed(count, place, "").as_str().to_owned()
}

/// `body`, a cursor of a listing of `state` up to its sum, with the sum a
/// listing of it writes.
fn summed_of(body: &str) -> String {
    let state = below("state");
    let listing = Listing::resumed(
        "std",
        ROOT,
        Place::Below(&state),
        Walk::deep(),
        &Cursor::start(),
    );
    let sum = summed(&listing.unwrap().bound(body));
    format!("{body}.{sum:016x}")
}

#[test]
fn a_cursor_is_read_only_as_this_listing_wrote_it() {
    let deep = Walk::deep();
    let good = written("std", deep, 4, "state/a/b");
    assert_eq!(read(&good), Ok(Some("state/a/b".to_owned())));
    let bad = Err(FilesErrorKind::BadCursor);
    // Another kind of implementation's, and one of a listing not deep.
    assert_eq!(read(&written("objects", deep, 4, "state/a/b")), bad);
    assert_eq!(read(&written("std", Walk::shallow(), 4, "state/a")), bad);
    // A text changed: its count, its place, its sum, its form.
    assert_eq!(read(&good.replace(".4.", ".5.")), bad);
    assert_eq!(read(&good.replace("2f62.", "2f63.")), bad);
    let (body, sum) = good.rsplit_once('.').unwrap();
    let other = if sum.starts_with('0') { "1" } else { "0" };
    assert_eq!(read(&format!("{body}.{other}{}", &sum[1..])), bad);
    assert_eq!(read(&good.replacen("w1", "w2", 1)), bad);
    assert_eq!(read(&good.to_uppercase()), bad);
    assert_eq!(read(&format!("{good}.")), bad);
    assert_eq!(read(&format!("{good}.0")), bad);
    assert_eq!(read(&format!(" {good}")), bad);
    // Parts left out, a count that is no number, a place that is no text.
    for cut in ["w1", "w1.std", "w1.std.d", "w1.std.d.4", "w1.std.d.4.", "."] {
        assert_eq!(read(cut), bad, "{cut}");
    }
    // A cursor with no part for a pin, summed as if that were its form.
    assert_eq!(read(&summed_of("w1.std.d.4.73746174652f61")), bad);
    // `state/a`, which the listing reads where the rest is as it writes it.
    let place = "73746174652f61";
    for (count, place) in [
        ("x", place),
        ("+4", place),
        ("04", place),
        ("4", "73746174652F61"),
        ("4", "73746174652f6"),
        ("4", "73746174652fzz"),
        ("4", "73746174652fff"),
    ] {
        let body = format!("w1.std.d.{count}.{place}.");
        assert_eq!(read(&summed_of(&body)), bad, "{body}");
    }
    // A pin is read from two digits a byte too, and is text.
    for pin in ["6", "zz", "ff", "6A"] {
        let body = format!("w1.std.d.4.{place}.{pin}");
        assert_eq!(read(&summed_of(&body)), bad, "{body}");
    }
    for pin in ["", "6a"] {
        let body = format!("w1.std.d.4.{place}.{pin}");
        assert_eq!(read(&summed_of(&body)), Ok(Some("state/a".to_owned())));
    }
}

#[test]
fn a_cursor_names_a_place_below_the_directory_within_the_depth() {
    let deep = Walk::deep();
    let bad = Err(FilesErrorKind::BadCursor);
    for (place, why) in [
        ("other/a", "it is below another directory"),
        ("state", "it is the directory itself"),
        ("stat", "it is beside the directory"),
        ("state/a/b/c", "it is deeper than the listing goes"),
        ("state//a", "it is no path as it is kept"),
        ("state/../a", "it climbs"),
        ("state/a/", "it is no path as it is kept"),
        ("", "it names nothing"),
    ] {
        assert_eq!(read(&written("std", deep, 1, place)), bad, "{why}");
    }
    for place in ["state/a", "state/a/b"] {
        assert_eq!(
            read(&written("std", deep, 1, place)),
            Ok(Some(place.to_owned()))
        );
    }
    // A listing of one directory goes on after a file in it.
    let alone = |place: &str| {
        let state = below("state");
        let text = written("std", Walk::shallow(), 1, place);
        let directory = Place::Below(&state);
        Listing::resumed("std", ROOT, directory, Walk::shallow(), &Cursor::new(text))
            .map(|listing| listing.after().map(str::to_owned))
            .map_err(|refused| refused.reason())
    };
    assert_eq!(alone("state/a"), Ok(Some("state/a".to_owned())));
    assert_eq!(alone("state/a/"), bad);
    assert_eq!(alone("state/a/b"), bad);
    assert_eq!(alone("state/a/b/"), bad);
    assert_eq!(alone("state/"), bad);
    // The root holds every path.
    let root = written_at("std", ROOT, Place::Root, deep, 0, "a");
    let listing = Listing::resumed("std", ROOT, Place::Root, deep, &Cursor::new(root)).unwrap();
    assert_eq!(listing.after(), Some("a"));
}

#[test]
fn a_cursor_is_taken_at_the_root_and_the_directory_it_was_made_for_alone() {
    let (state, deeper) = (below("state"), below("state/a"));
    let walk = Walk::deep();
    let text = written("std", walk, 1, "state/a/b");
    let taken = |root: &str, directory: Place<'_>| {
        Listing::resumed("std", root, directory, walk, &Cursor::new(text.as_str()))
            .map(|listing| listing.after().map(str::to_owned))
            .map_err(|refused| refused.reason())
    };
    assert_eq!(
        taken(ROOT, Place::Below(&state)),
        Ok(Some("state/a/b".to_owned()))
    );
    let bad = Err(FilesErrorKind::BadCursor);
    // The place lies below each of these, and the cursor is of none.
    assert_eq!(taken(ROOT, Place::Root), bad);
    assert_eq!(taken(ROOT, Place::Below(&deeper)), bad);
    for root in [
        "",
        "/srv/kep",
        "/srv/kept/",
        "/srv/other",
        "/srv/kept\0state",
    ] {
        assert_eq!(taken(root, Place::Below(&state)), bad, "{root:?}");
    }
    // A root and a directory are summed apart: one that ends as the other
    // begins is not the two of another listing.
    let split = written_at(
        "std",
        "/srv",
        Place::Below(&below("kept")),
        walk,
        1,
        "kept/a",
    );
    let joined = Listing::resumed("std", "/srv\0kept", Place::Root, walk, &Cursor::new(split));
    assert_eq!(joined.unwrap_err().reason(), FilesErrorKind::BadCursor);
}

#[test]
fn a_cursor_keeps_what_its_listing_is_pinned_to() {
    let walk = Walk::deep().by(1);
    assert_eq!(fresh(walk).pin(), None);
    let mut first = fresh(walk).pinned("c0ffee");
    assert_eq!(first.pin(), Some("c0ffee"));
    assert_eq!(first.offer("a", EntryKind::File), Ok(true));
    let next = first.paused().into_parts().1.unwrap();
    assert_eq!(next.as_str(), "w1.std.d.1.61.633066666565.7e5a0dc98b2ee8d7");
    // The next page reads the pin, and hands it on unasked.
    let mut second = Listing::resumed("std", ROOT, Place::Root, walk, &next).unwrap();
    assert_eq!(second.pin(), Some("c0ffee"));
    assert_eq!(second.offer("b", EntryKind::File), Ok(true));
    let after = second.paused().into_parts().1.unwrap();
    assert_eq!(
        after.as_str(),
        "w1.std.d.2.62.633066666565.7e4d74095af1ef49"
    );
    // A page pinned anew writes the new pin, and one pinned to nothing none.
    let third = Listing::resumed("std", ROOT, Place::Root, walk, &after).unwrap();
    assert_eq!(third.pinned("").pin(), None);
    // A pin changed in the text is another cursor than the one written.
    let changed = next.as_str().replace("633066666565", "633066666564");
    let refused = Listing::resumed("std", ROOT, Place::Root, walk, &Cursor::new(changed));
    assert_eq!(refused.unwrap_err().reason(), FilesErrorKind::BadCursor);
}

#[test]
fn a_cursor_is_read_within_its_bound() {
    // The text is 30 bytes and two for each byte of the place.
    let walk = Walk::deep().within_depth(1_000);
    let place = |length: usize| {
        let mut place = "a".repeat(99);
        while place.len() < length {
            place.push('/');
            place.push_str(&"a".repeat(99));
        }
        place.truncate(length);
        place
    };
    let at_root = |place: &str| written_at("std", ROOT, Place::Root, walk, 10, place);
    let fits = at_root(&place((MOST_CURSOR_BYTES - 30) / 2));
    assert_eq!(fits.len(), MOST_CURSOR_BYTES);
    assert_eq!(MOST_CURSOR_BYTES, 65_536);
    let resumed = Listing::resumed("std", ROOT, Place::Root, walk, &Cursor::new(fits));
    assert!(resumed.is_ok(), "{resumed:?}");
    let over = at_root(&place((MOST_CURSOR_BYTES - 30) / 2 + 1));
    assert_eq!(over.len(), MOST_CURSOR_BYTES + 2);
    let refused = Listing::resumed("std", ROOT, Place::Root, walk, &Cursor::new(over));
    assert_eq!(refused.unwrap_err().reason(), FilesErrorKind::BadCursor);
}

#[test]
fn the_sum_of_a_text_is_fnv_1a_in_64_bits() {
    assert_eq!(summed(b""), 0xcbf2_9ce4_8422_2325);
    assert_eq!(summed(b"a"), 0xaf63_dc4c_8601_ec8c);
}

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
