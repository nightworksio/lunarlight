use lunarlight_forge::Api;
use lunarlight_testkit::exchange::response;

use super::*;

fn repository() -> Repository {
    Api::github().repository("acme/app").unwrap()
}

fn files() -> BranchFiles<()> {
    BranchFiles::new(repository(), "state", ()).unwrap()
}

fn below(path: &str) -> Below {
    Below::new(path).unwrap()
}

#[test]
fn a_handle_is_made_of_a_branch_a_forge_is_asked_for() {
    for branch in ["", ".", ".."] {
        let refused = BranchFiles::new(repository(), branch, ()).unwrap_err();
        assert_eq!(refused.reason(), FilesErrorKind::Refused, "{branch:?}");
        assert_eq!(refused.path(), ".");
    }
    let files = BranchFiles::new(repository(), "feature/x", ()).unwrap();
    assert_eq!(files.reference, "feature/x");
    assert_eq!(files.message, MESSAGE);
    assert_eq!(files.marker, MARKER);
    assert_eq!(files.guard, GUARD);
    assert_eq!(files.root, Vec::<String>::new());
}

#[test]
fn a_path_is_below_the_root_of_the_branch_or_the_directory_named() {
    let at_root = files();
    assert_eq!(at_root.full(below("a/b").segments()), "a/b");
    assert_eq!(at_root.full(&[]), "");
    assert_eq!(at_root.marker_of(below("a/b").segments()), "a/b/.gitkeep");
    let deeper = files().below(&below("state/jobs"));
    assert_eq!(deeper.root, ["state", "jobs"]);
    assert_eq!(deeper.full(below("a/b").segments()), "state/jobs/a/b");
    assert_eq!(deeper.full(&[]), "state/jobs");
    assert_eq!(
        deeper.marker_of(below("a").segments()),
        "state/jobs/a/.gitkeep"
    );
}

#[test]
fn a_commit_is_made_with_the_message_named_and_never_a_blank_one() {
    let files = files().message("Keep the state [skip ci]").unwrap();
    assert_eq!(files.message, "Keep the state [skip ci]");
    assert_eq!(files.stage().len(), 0);
    for blank in ["", "  ", "\n\t"] {
        let refused = self::files().message(blank).unwrap_err();
        assert_eq!(refused.reason(), FilesErrorKind::Refused, "{blank:?}");
        assert_eq!(refused.detail(), "a commit's message is blank");
    }
}

#[test]
fn the_marker_and_the_guard_are_each_one_name_every_file_system_takes() {
    let files = files().marker(".keep").unwrap().guard(".lock").unwrap();
    assert_eq!(
        (files.marker.as_str(), files.guard.as_str()),
        (".keep", ".lock")
    );
    for name in ["", ".", "a/b", "./a", "a/", "CON", "a:b", "a\0b", ".."] {
        let refused = self::files().marker(name).unwrap_err();
        assert_eq!(refused.reason(), FilesErrorKind::Refused, "{name:?}");
        assert_eq!(
            refused.detail(),
            "the name is not one name every file system takes"
        );
        assert_eq!(refused.path(), ".");
        assert!(self::files().guard(name).is_err(), "{name:?}");
    }
    assert_eq!(one_name("kept").unwrap(), "kept");
}

#[test]
fn no_path_names_a_marker_or_at_the_root_of_the_branch_the_guard() {
    let files = files();
    for open in [
        "a",
        "a/b",
        "a/.guard",
        "a/.guard/b",
        ".gitkeeper",
        ".guards/a",
    ] {
        assert_eq!(files.open(&below(open)), Ok(()), "{open}");
    }
    for kept in [
        ".gitkeep",
        "a/.gitkeep",
        "a/.gitkeep/b",
        ".guard",
        ".guard/a",
    ] {
        let refused = files.open(&below(kept)).unwrap_err();
        assert_eq!(refused.reason(), FilesErrorKind::Refused, "{kept}");
        assert_eq!(refused.path(), kept);
        assert_eq!(
            refused.detail(),
            "the name is kept for a directory's marker or the branch's guard"
        );
    }
    // Below a directory of the branch the guard is not the handle's to
    // meet: it is at the root of the branch.
    let deeper = self::files().below(&below("state"));
    assert_eq!(deeper.open(&below(".guard/a")), Ok(()));
    assert!(deeper.open(&below("a/.gitkeep")).is_err());
    let named = self::files()
        .marker(".keep")
        .unwrap()
        .guard("lock")
        .unwrap();
    assert_eq!(named.open(&below(".gitkeep")), Ok(()));
    assert_eq!(named.open(&below(".guard/a")), Ok(()));
    assert!(named.open(&below("a/.keep")).is_err());
    assert!(named.open(&below("lock/a")).is_err());
    assert_eq!(named.open(&below("a/lock")), Ok(()));
}

#[test]
fn a_handle_is_shown_by_where_it_is_and_nothing_it_holds() {
    let shown = format!("{:?}", files().below(&below("state/jobs")));
    assert!(shown.starts_with("BranchFiles { forge: "), "{shown}");
    assert!(
        shown
            .ends_with(", repository: \"acme/app\", branch: \"state\", root: \"state/jobs\", .. }"),
        "{shown}"
    );
}

#[test]
fn what_a_forge_answered_is_refused_in_its_words_and_escaped_where_it_is_no_file() {
    let path = below("state/kept");
    let unnamed = repository().branch("").unwrap_err();
    let refused = failed(Place::Below(&path), &unnamed);
    assert_eq!(refused.reason(), FilesErrorKind::Refused);
    assert_eq!(refused.path(), "state/kept");
    assert_eq!(refused.detail(), unnamed.to_string());
    let mut read = repository().file("state", "kept").unwrap();
    read.start();
    let Err(directory) = read.answer(response(200, &[], "[]")) else {
        panic!("a directory was read as a file");
    };
    assert_eq!(directory.reason(), Kind::NotAFile);
    let escaped = failed(Place::Root, &directory);
    assert_eq!(escaped.reason(), FilesErrorKind::Escaped);
    assert_eq!(escaped.path(), ".");
}

#[test]
fn a_forge_that_failed_itself_or_slowed_the_caller_is_unavailable() {
    for (status, reason) in [
        (500, FilesErrorKind::Unavailable),
        (503, FilesErrorKind::Unavailable),
        (403, FilesErrorKind::Refused),
        (401, FilesErrorKind::Refused),
    ] {
        let mut read = repository().file("state", "kept").unwrap();
        read.start();
        let Err(error) = read.answer(response(status, &[], "{}")) else {
            panic!("{status} was read as a file");
        };
        assert_eq!(error.transient(), reason == FilesErrorKind::Unavailable);
        let told = failed(Place::Root, &error);
        assert_eq!(told.reason(), reason, "{status}");
    }
}

#[test]
fn a_call_given_up_says_why() {
    let path = below("state/kept");
    let gone = no_branch(Place::Below(&path));
    assert_eq!(gone.reason(), FilesErrorKind::Absent);
    assert_eq!(gone.path(), "state/kept");
    assert_eq!(
        gone.detail(),
        "the branch is not there, or the token is not shown it"
    );
    let tired = exhausted(Place::Root);
    assert_eq!(tired.reason(), FilesErrorKind::Refused);
    assert_eq!(
        tired.detail(),
        "the forge refused the commit 5 times, as the branch kept moving on or holds what no \
         write is made over"
    );
}
