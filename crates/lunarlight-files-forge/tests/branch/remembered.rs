//! A handle reads its own writes where the forge answers late.

use lunarlight_files::{Files as _, Kept};
use lunarlight_files_forge::{Expect, MOST_OVERRULED};
use lunarlight_forge::Forge;

use super::stand::Stand;
use super::{FORGES, below, driven, files};

#[test]
fn a_handle_reads_what_it_wrote_though_the_branch_is_answered_as_before() {
    for forge in FORGES {
        let stand = Stand::new(forge);
        let files = files(&stand);
        let at = below("state/value");
        assert_eq!(driven(files.read(&at, 8)).unwrap(), None);
        driven(files.write(&at, b"1".to_vec(), Kept::PRIVATE)).unwrap();
        // Every read of the branch is answered a commit late from here on.
        stand.lagging(1);
        assert_eq!(
            driven(files.read(&at, 8)).unwrap(),
            Some(b"1".to_vec()),
            "{forge:?}"
        );
        assert!(driven(files.exists(&at)).unwrap(), "{forge:?}");
        // A write on the late answer is made on what the handle wrote.
        driven(files.write(&at, b"2".to_vec(), Kept::PRIVATE)).unwrap();
        assert_eq!(stand.file("state/value"), Some(b"2".to_vec()), "{forge:?}");
        assert_eq!(
            driven(files.read(&at, 8)).unwrap(),
            Some(b"2".to_vec()),
            "{forge:?}"
        );
        assert!(!driven(files.create(&at, b"3".to_vec(), Kept::PRIVATE)).unwrap());
        // The file is at the root of its commit's one file, so its removal
        // is one file's write, which every forge compares at the head.
        let top = below("top");
        driven(files.write(&top, b"4".to_vec(), Kept::PRIVATE)).unwrap();
        assert!(driven(files.remove(&top)).unwrap(), "{forge:?}");
        assert_eq!(driven(files.read(&top, 8)).unwrap(), None, "{forge:?}");
        assert!(!driven(files.remove(&top)).unwrap(), "{forge:?}");
        assert_eq!(stand.strays(), Vec::<String>::new(), "{forge:?}");
    }
}

#[test]
fn a_commit_of_several_files_is_made_on_the_handles_write_though_the_branch_is_answered_late() {
    // GitHub's commit of several files starts from a head. The handle
    // names the commit it read at, its own last write, so the commit is
    // made on it whatever head GitHub answers of the branch; Forgejo and
    // GitLab compare several files in the commit itself.
    for forge in FORGES {
        let stand = Stand::new(forge);
        let files = files(&stand);
        let at = below("state/value");
        driven(files.write(&at, b"1".to_vec(), Kept::PRIVATE)).unwrap();
        driven(files.write(&at, b"2".to_vec(), Kept::PRIVATE)).unwrap();
        let wrote = stand.head();
        stand.lagging(1);
        let before = stand.asked().len();
        // The removal makes the directory's marker with it: two files.
        assert!(driven(files.remove(&at)).unwrap(), "{forge:?}");
        assert_eq!(stand.file("state/value"), None, "{forge:?}");
        assert_eq!(stand.file("state/.gitkeep"), Some(Vec::new()), "{forge:?}");
        assert_ne!(stand.head(), wrote, "{forge:?}");
        assert_eq!(stand.strays(), Vec::<String>::new(), "{forge:?}");
        if forge == Forge::GitHub {
            // One read of the branch, the call's own, and the commit the
            // handle wrote read for its tree; the commit is made at once.
            let asked = stand.asked().split_off(before);
            let of = |needle: &str| asked.iter().filter(|line| line.contains(needle)).count();
            assert_eq!(of("GET /branches/"), 1, "{asked:?}");
            assert_eq!(of(&format!("GET /git/commits/{wrote}")), 1, "{asked:?}");
            assert_eq!(of("PATCH /git/refs/heads/"), 1, "{asked:?}");
        }
    }
}

#[test]
fn a_commit_from_a_head_another_moved_the_branch_on_from_is_read_again() {
    // Another's commit lands as the handle's commit of several files is
    // asked for: the branch is no longer at the head it names, GitHub
    // moves no branch back, and the call reads again and lands.
    let stand = Stand::new(Forge::GitHub);
    let files = files(&stand);
    let at = below("state/value");
    driven(files.write(&at, b"1".to_vec(), Kept::PRIVATE)).unwrap();
    stand.racing(&[("beside", Some(&b"theirs"[..]))]);
    assert!(driven(files.remove(&at)).unwrap());
    assert_eq!(stand.file("beside"), Some(b"theirs".to_vec()));
    assert_eq!(stand.file("state/value"), None);
    assert_eq!(stand.file("state/.gitkeep"), Some(Vec::new()));
    assert_eq!(stand.count("PATCH /git/refs/heads/"), 2);
    assert_eq!(stand.strays(), Vec::<String>::new());
}

#[test]
fn another_handle_believes_the_late_answer_and_this_one_a_newer_head() {
    for forge in FORGES {
        let stand = Stand::new(forge);
        let files = files(&stand);
        let at = below("state/value");
        driven(files.write(&at, b"mine".to_vec(), Kept::PRIVATE)).unwrap();
        stand.lagging(1);
        // A handle that wrote nothing has nothing to overrule it by.
        let other = self::files(&stand);
        assert_eq!(driven(other.read(&at, 8)).unwrap(), None, "{forge:?}");
        // Another's commits, the second of which is answered: a head the
        // handle never saw is newer than its write.
        stand.put("state/value", b"theirs");
        assert_eq!(
            driven(files.read(&at, 8)).unwrap(),
            Some(b"mine".to_vec()),
            "{forge:?}"
        );
        stand.put("beside", b"2");
        assert_eq!(
            driven(files.read(&at, 8)).unwrap(),
            Some(b"theirs".to_vec()),
            "{forge:?}"
        );
    }
}

#[test]
fn a_file_put_back_as_it_was_is_read_as_it_is() {
    // A, B, A: the file's revision on GitHub and Forgejo is the one it
    // had, and the commit it was put back by is none the handle saw.
    for forge in FORGES {
        let stand = Stand::new(forge);
        stand.put("state/value", b"A");
        let files = files(&stand);
        let at = below("state/value");
        assert_eq!(driven(files.read(&at, 8)).unwrap(), Some(b"A".to_vec()));
        driven(files.write(&at, b"B".to_vec(), Kept::PRIVATE)).unwrap();
        stand.put("state/value", b"A");
        assert_eq!(
            driven(files.read(&at, 8)).unwrap(),
            Some(b"A".to_vec()),
            "{forge:?}"
        );
    }
}

#[test]
fn a_branch_set_back_is_read_as_it_is_once_told_or_after_so_many_answers() {
    for forge in FORGES {
        let stand = Stand::new(forge);
        let files = files(&stand);
        let at = below("state/value");
        driven(files.write(&at, b"1".to_vec(), Kept::PRIVATE)).unwrap();
        // The branch answers the head from before the write, as one set
        // back to it by force would.
        stand.lagging(1);
        for _ in 0..MOST_OVERRULED {
            assert!(driven(files.exists(&at)).unwrap(), "{forge:?}");
        }
        assert!(!driven(files.exists(&at)).unwrap(), "{forge:?}");

        let stand = Stand::new(forge);
        let files = self::files(&stand);
        driven(
            files
                .stage()
                .put(&at, b"1".to_vec(), Expect::Absent)
                .commit(),
        )
        .unwrap();
        stand.lagging(1);
        assert!(driven(files.exists(&at)).unwrap(), "{forge:?}");
        files.forget();
        assert!(!driven(files.exists(&at)).unwrap(), "{forge:?}");
    }
}
