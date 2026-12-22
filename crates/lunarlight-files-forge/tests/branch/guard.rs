//! The guard a branch holds on GitLab, which makes of two commits that
//! read one head one alone.

use lunarlight_files::{Files as _, Kept};
use lunarlight_files_forge::{Error, Expect};
use lunarlight_forge::{Forge, Revision};

use super::stand::Stand;
use super::{below, driven, files};

/// Every path the guard's directory holds.
fn guards(stand: &Stand) -> Vec<String> {
    let held = stand.paths().into_iter();
    held.filter(|path| path.starts_with(".guard/")).collect()
}

#[test]
fn every_commit_on_gitlab_replaces_the_guard_by_one_named_after_its_head() {
    let stand = Stand::new(Forge::GitLab);
    let files = files(&stand);
    assert_eq!(guards(&stand), Vec::<String>::new());
    let first = stand.head();
    driven(files.write(&below("a"), b"1".to_vec(), Kept::PRIVATE)).unwrap();
    assert_eq!(guards(&stand), [format!(".guard/{first}")]);
    assert_eq!(
        stand.file(&format!(".guard/{first}")),
        Some(first.into_bytes())
    );
    let second = stand.head();
    assert!(driven(files.remove(&below("a"))).unwrap());
    assert_eq!(guards(&stand), [format!(".guard/{second}")]);
    // A call that writes nothing leaves the guard as it is.
    assert!(!driven(files.remove(&below("a"))).unwrap());
    assert_eq!(driven(files.read(&below("a"), 8)).unwrap(), None);
    assert_eq!(guards(&stand), [format!(".guard/{second}")]);
    let third = stand.head();
    let staged = files
        .stage()
        .put(&below("b"), b"2".to_vec(), Expect::Absent);
    driven(staged.commit()).unwrap();
    assert_eq!(guards(&stand), [format!(".guard/{third}")]);
    assert_eq!(stand.strays(), Vec::<String>::new());
}

#[test]
fn the_guard_is_kept_where_the_handle_is_told() {
    let stand = Stand::new(Forge::GitLab);
    let files = files(&stand).guard(".lock").unwrap();
    let head = stand.head();
    driven(files.write(&below(".guard/mine"), b"1".to_vec(), Kept::PRIVATE)).unwrap();
    let listed = stand.paths();
    assert_eq!(
        listed,
        [
            ".guard/mine".to_owned(),
            format!(".lock/{head}"),
            "README.md".to_owned()
        ]
    );
}

#[test]
fn github_and_forgejo_compare_in_the_commit_and_hold_no_guard() {
    for forge in [Forge::GitHub, Forge::Forgejo] {
        let stand = Stand::new(forge);
        let files = files(&stand);
        driven(files.write(&below("a"), b"1".to_vec(), Kept::PRIVATE)).unwrap();
        assert!(driven(files.remove(&below("a"))).unwrap());
        assert_eq!(guards(&stand), Vec::<String>::new(), "{forge:?}");
        assert_eq!(stand.count(".guard"), 0, "{forge:?}");
    }
}

#[test]
fn a_writer_that_lands_between_gitlabs_compare_and_its_commit_is_not_written_over() {
    let stand = Stand::new(Forge::GitLab);
    let files = files(&stand);
    let at = below("state/value");
    driven(files.write(&at, b"old".to_vec(), Kept::PRIVATE)).unwrap();
    let before = driven(files.held(&at, 8)).unwrap().unwrap();
    // Another handle's commit, as it is on the branch: the file replaced,
    // and the guard it read replaced by its own.
    let (was, head) = (guards(&stand).remove(0), stand.head());
    let now = format!(".guard/{head}");
    stand.landing(&[
        ("state/value", Some(&b"theirs"[..])),
        (was.as_str(), None),
        (now.as_str(), Some(head.as_bytes())),
    ]);
    let staged = files
        .stage()
        .put(&at, b"mine".to_vec(), Expect::At(before.revision().clone()));
    let refused = driven(staged.commit()).unwrap_err();
    assert_eq!(
        refused,
        Error::Conflict {
            paths: vec!["state/value".to_owned()]
        }
    );
    assert_eq!(stand.file("state/value"), Some(b"theirs".to_vec()));
    assert_eq!(guards(&stand), [now]);
    // GitLab took the first commit's compare, and refused its commit.
    assert_eq!(stand.count("POST /repository/commits"), 2);
    assert_eq!(stand.strays(), Vec::<String>::new());
}

#[test]
fn a_push_that_leaves_the_guard_between_the_two_is_what_the_guard_does_not_hold() {
    // What the crate says it does not close: a writer that goes round the
    // handle, in the moment between GitLab's compare and its commit.
    let stand = Stand::new(Forge::GitLab);
    let files = files(&stand);
    let at = below("state/value");
    driven(files.write(&at, b"old".to_vec(), Kept::PRIVATE)).unwrap();
    let held = driven(files.held(&at, 8)).unwrap().unwrap();
    stand.landing(&[("state/value", Some(&b"by hand"[..]))]);
    let staged = files
        .stage()
        .put(&at, b"mine".to_vec(), Expect::At(held.revision().clone()));
    driven(staged.commit()).unwrap();
    assert_eq!(stand.file("state/value"), Some(b"mine".to_vec()));
}

#[test]
fn a_branch_that_came_to_hold_several_guards_holds_one_again() {
    let stand = Stand::new(Forge::GitLab);
    stand.put(".guard/one", b"one");
    stand.put(".guard/other", b"other");
    let head = stand.head();
    let files = files(&stand);
    driven(files.write(&below("a"), b"1".to_vec(), Kept::PRIVATE)).unwrap();
    assert_eq!(guards(&stand), [format!(".guard/{head}")]);
    // No listing of the root names the guard, and no path reaches it.
    let root = driven(files.list(lunarlight_files::Place::Root, 8))
        .unwrap()
        .unwrap();
    let names: Vec<&str> = root.iter().map(lunarlight_files::Entry::name).collect();
    assert_eq!(names, ["README.md", "a"]);
    let stale = Revision::new("0000");
    let reached = files
        .stage()
        .remove(&below(&format!(".guard/{head}")), stale);
    assert_eq!(driven(reached.commit()).unwrap_err().kind(), "refused");
}
