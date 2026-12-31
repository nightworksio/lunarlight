//! Several files written and removed as one commit, each only where the
//! branch holds what is expected of it.

use lunarlight_files::{Files as _, FilesErrorKind, Kept};
use lunarlight_files_forge::{BranchFiles, Error, Expect, MOST_TRIES};
use lunarlight_forge::{Author, Forge, Revision};

use super::stand::{BRANCH, COMPARING_MOVE, Stand, several_of};
use super::{FORGES, below, driven, files};

fn revision(stand: &Stand, path: &str) -> Revision {
    Revision::new(stand.revision(path).unwrap())
}

#[test]
fn a_stage_lands_as_one_commit_of_every_file_it_names() {
    for forge in FORGES {
        let stand = Stand::new(forge);
        stand.put("kept/replaced", b"old");
        stand.put("kept/removed", b"gone soon");
        let files = files(&stand);
        let commits = stand.messages().len();
        let landed = files
            .stage()
            .message("Move the state on")
            .put(&below("made/deep/one"), b"1".to_vec(), Expect::Absent)
            .put(&below("made/two"), b"2".to_vec(), Expect::Absent)
            .put(
                &below("kept/replaced"),
                b"new".to_vec(),
                Expect::At(revision(&stand, "kept/replaced")),
            )
            .remove(&below("kept/removed"), revision(&stand, "kept/removed"));
        assert_eq!(landed.len(), 4);
        let landed = driven(landed.commit()).unwrap();
        assert_eq!(landed.commit(), stand.head(), "{forge:?}");
        assert_eq!(stand.messages().len(), commits + 1, "{forge:?}");
        assert_eq!(
            stand.messages().last().map(String::as_str),
            Some("Move the state on")
        );
        assert_eq!(stand.file("made/deep/one"), Some(b"1".to_vec()));
        assert_eq!(stand.file("made/two"), Some(b"2".to_vec()));
        assert_eq!(stand.file("kept/replaced"), Some(b"new".to_vec()));
        assert_eq!(stand.file("kept/removed"), None);
        // The directory a file was taken from is left there.
        assert_eq!(stand.file("kept/.gitkeep"), Some(Vec::new()), "{forge:?}");
        // The handle reads what it staged.
        assert_eq!(
            driven(files.read(&below("made/two"), 8)).unwrap(),
            Some(b"2".to_vec())
        );
        assert_eq!(stand.strays(), Vec::<String>::new(), "{forge:?}");
    }
}

#[test]
fn a_stage_of_one_file_is_a_write_that_expects() {
    for forge in FORGES {
        let stand = Stand::new(forge);
        let files = files(&stand);
        let at = below("state/value");
        let put = |contents: &[u8], expect| {
            driven(files.stage().put(&at, contents.to_vec(), expect).commit())
        };
        put(b"1", Expect::Absent).unwrap();
        let again = put(b"2", Expect::Absent).unwrap_err();
        assert_eq!(
            again,
            Error::Conflict {
                paths: vec!["state/value".to_owned()]
            }
        );
        let held = driven(files.held(&at, 8)).unwrap().unwrap();
        put(b"2", Expect::At(held.revision().clone())).unwrap();
        // The revision it was at is no more the file's.
        let stale = put(b"3", Expect::At(held.revision().clone())).unwrap_err();
        assert_eq!(stale.kind(), "conflict", "{forge:?}");
        assert_eq!(stand.file("state/value"), Some(b"2".to_vec()), "{forge:?}");
        // A removal leaves the directory there, by its marker.
        let held = driven(files.held(&at, 8)).unwrap().unwrap();
        driven(files.stage().remove(&at, held.revision().clone()).commit()).unwrap();
        assert_eq!(stand.file("state/value"), None);
        assert_eq!(stand.file("state/.gitkeep"), Some(Vec::new()), "{forge:?}");
        assert_eq!(stand.strays(), Vec::<String>::new(), "{forge:?}");
    }
}

#[test]
fn a_conflict_names_every_file_that_broke_its_expectation_and_nothing_is_written() {
    for forge in FORGES {
        let stand = Stand::new(forge);
        stand.put("is/there", b"1");
        stand.put("is/changed", b"old");
        let old = revision(&stand, "is/changed");
        stand.put("is/changed", b"new");
        stand.put("is/kept", b"3");
        stand.put("dir/file", b"4");
        let head = stand.head();
        let files = files(&stand);
        let refused = files
            .stage()
            .put(&below("fine/made"), b"a".to_vec(), Expect::Absent)
            .put(&below("is/there"), b"b".to_vec(), Expect::Absent)
            .put(&below("is/changed"), b"c".to_vec(), Expect::At(old.clone()))
            .put(
                &below("is/kept"),
                b"d".to_vec(),
                Expect::At(revision(&stand, "is/kept")),
            )
            .put(&below("not/there"), b"e".to_vec(), Expect::At(old.clone()))
            .remove(&below("gone"), old.clone())
            .put(&below("dir"), b"f".to_vec(), Expect::Absent)
            .remove(&below("dir/file"), old)
            .commit();
        let refused = driven(refused).unwrap_err();
        let broken = [
            "is/there",
            "is/changed",
            "not/there",
            "gone",
            "dir",
            "dir/file",
        ];
        assert_eq!(refused.paths(), broken, "{forge:?}");
        assert_eq!(refused.kind(), "conflict");
        assert_eq!(stand.head(), head, "{forge:?}");
        assert_eq!(stand.count(several_of(forge)), 0, "{forge:?}");
        assert_eq!(stand.strays(), Vec::<String>::new(), "{forge:?}");
    }
}

#[test]
fn a_file_another_changed_under_a_stage_is_a_conflict_and_not_written_over() {
    for forge in FORGES {
        let stand = Stand::new(forge);
        stand.put("a/one", b"1");
        stand.put("a/two", b"2");
        let files = files(&stand);
        // Another replaces a file after the stage compared it.
        stand.racing(&[("a/two", Some(&b"theirs"[..]))]);
        let refused = files
            .stage()
            .put(
                &below("a/one"),
                b"mine".to_vec(),
                Expect::At(revision(&stand, "a/one")),
            )
            .put(
                &below("a/two"),
                b"mine".to_vec(),
                Expect::At(revision(&stand, "a/two")),
            )
            .commit();
        let refused = driven(refused).unwrap_err();
        assert_eq!(
            refused,
            Error::Conflict {
                paths: vec!["a/two".to_owned()]
            },
            "{forge:?}"
        );
        assert_eq!(stand.file("a/one"), Some(b"1".to_vec()), "{forge:?}");
        assert_eq!(stand.file("a/two"), Some(b"theirs".to_vec()), "{forge:?}");
        // Another's commit of a file the stage does not name: it lands.
        stand.racing(&[("beside", Some(&b"theirs"[..]))]);
        let landed = files
            .stage()
            .put(
                &below("a/one"),
                b"mine".to_vec(),
                Expect::At(revision(&stand, "a/one")),
            )
            .put(&below("a/three"), b"mine".to_vec(), Expect::Absent)
            .commit();
        driven(landed).unwrap();
        assert_eq!(stand.file("a/one"), Some(b"mine".to_vec()), "{forge:?}");
        assert_eq!(stand.file("beside"), Some(b"theirs".to_vec()), "{forge:?}");
        assert_eq!(stand.strays(), Vec::<String>::new(), "{forge:?}");
    }
}

#[test]
fn a_stage_lands_through_the_rest_api_where_graphql_refuses_the_token() {
    let stand = Stand::new(Forge::GitHub);
    let files = files(&stand);
    stand.answering("POST /graphql", 403, r#"{"message":"no"}"#);
    let landed = files
        .stage()
        .put(&below("a"), b"1".to_vec(), Expect::Absent)
        .put(&below("b"), b"2".to_vec(), Expect::Absent)
        .commit();
    assert_eq!(driven(landed).unwrap().commit(), stand.head());
    assert_eq!(stand.file("b"), Some(b"2".to_vec()));
    assert_eq!(stand.count(COMPARING_MOVE), 0);
    assert_eq!(stand.count("PATCH /git/refs/heads/state"), 1);
    assert_eq!(stand.strays(), Vec::<String>::new());
}

#[test]
fn a_stage_no_commit_is_made_of_is_refused_as_the_port_refuses() {
    for forge in FORGES {
        let stand = Stand::new(forge);
        stand.put("file", b"1");
        let files = files(&stand);
        let put = |path: &str| files.stage().put(&below(path), Vec::new(), Expect::Absent);
        let empty = driven(files.stage().commit()).unwrap_err();
        assert_eq!(empty.kind(), "refused");
        assert_eq!(empty.paths(), [] as [String; 0]);
        let kept = driven(put("a/.gitkeep").commit()).unwrap_err();
        assert_eq!(kept.kind(), "refused");
        let twice = driven(
            put("a")
                .put(&below("a"), Vec::new(), Expect::Absent)
                .commit(),
        );
        assert_eq!(twice.unwrap_err().kind(), "refused");
        assert_eq!(stand.asked(), Vec::<String>::new(), "{forge:?}");
        // A file on the way to a path is no directory.
        let through = driven(put("file/below").commit()).unwrap_err();
        assert!(matches!(&through, Error::Refused(why) if why.reason() == FilesErrorKind::Escaped));
        assert_eq!(through.kind(), "escaped", "{forge:?}");
        let blank = driven(put("b").message(" ").commit()).unwrap_err();
        assert_eq!(blank.kind(), "refused", "{forge:?}");
        assert_eq!(stand.file("b"), None);

        let nowhere = Stand::without_branch(forge);
        let files = BranchFiles::new(nowhere.repository(), BRANCH, &nowhere).unwrap();
        let absent = files
            .stage()
            .put(&below("a"), Vec::new(), Expect::Absent)
            .commit();
        assert_eq!(driven(absent).unwrap_err().kind(), "absent", "{forge:?}");
    }
}

#[test]
fn a_stage_refused_as_a_conflict_by_the_forge_is_tried_so_many_times() {
    for forge in FORGES {
        let stand = Stand::new(forge);
        let files = files(&stand);
        let stage = || {
            files
                .stage()
                .put(&below("a"), b"1".to_vec(), Expect::Absent)
                .put(&below("b"), b"2".to_vec(), Expect::Absent)
        };
        for _ in 0..MOST_TRIES {
            stand.conflicting(several_of(forge));
        }
        let refused = driven(stage().commit()).unwrap_err();
        assert_eq!(refused.kind(), "refused", "{forge:?}");
        assert_eq!(stand.count(several_of(forge)), MOST_TRIES, "{forge:?}");
        assert_eq!(stand.file("a"), None);
        for _ in 0..MOST_TRIES - 1 {
            stand.conflicting(several_of(forge));
        }
        driven(stage().commit()).unwrap();
        assert_eq!(stand.count(several_of(forge)), 2 * MOST_TRIES, "{forge:?}");
        assert_eq!(stand.file("b"), Some(b"2".to_vec()), "{forge:?}");
        // What the port writes is unchanged by a stage beside it.
        driven(files.write(&below("a"), b"3".to_vec(), Kept::PRIVATE)).unwrap();
        assert_eq!(stand.file("a"), Some(b"3".to_vec()));
    }
}

#[test]
fn each_commit_names_the_author_and_the_committer_its_files_name() {
    let (ada, bea) = (
        Author::new("Ada", "ada@example.com"),
        Author::new("Bea", "bea@example.com"),
    );
    for forge in FORGES {
        let stand = Stand::new(forge);
        let files = files(&stand).by(ada.clone());
        driven(files.write(&below("a"), b"1".to_vec(), Kept::PRIVATE)).unwrap();
        let stage = files
            .stage()
            .by(bea.clone())
            .put(&below("b"), b"2".to_vec(), Expect::Absent)
            .put(&below("c"), b"3".to_vec(), Expect::Absent);
        driven(stage.commit()).unwrap();
        assert_eq!(stand.authors(), ["Ada", "Bea"], "{forge:?}");
        assert_eq!(stand.committers(), Vec::<String>::new(), "{forge:?}");
        let committed = files.committed_by(bea.clone());
        let written = driven(committed.write(&below("d"), b"4".to_vec(), Kept::PRIVATE));
        if forge == Forge::GitLab {
            // GitLab commits as the token's account, and names no other.
            assert_eq!(written.unwrap_err().reason(), FilesErrorKind::Refused);
            assert_eq!(stand.file("d"), None);
        } else {
            written.unwrap();
            assert_eq!(stand.committers(), ["Bea"], "{forge:?}");
        }
        // A stage names a committer of its own, in place of the handle's.
        let handle = super::files(&stand);
        let stage = handle.stage().committed_by(ada.clone()).put(
            &below("e"),
            b"5".to_vec(),
            Expect::Absent,
        );
        let staged = driven(stage.commit());
        if forge == Forge::GitLab {
            assert!(staged.is_err(), "{forge:?}");
            assert_eq!(stand.file("e"), None);
        } else {
            staged.unwrap();
            assert_eq!(stand.committers(), ["Bea", "Ada"], "{forge:?}");
        }
        assert_eq!(stand.strays(), Vec::<String>::new(), "{forge:?}");
    }
}
