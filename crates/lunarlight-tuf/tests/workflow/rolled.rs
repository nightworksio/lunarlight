//! Files that are older than what was trusted, and files that do not belong
//! together.

use lunarlight_store::{Current, Kv};
use lunarlight_testkit::{FakeKv, FalselyCurrent, LaggingKv};
use lunarlight_tuf::{File, Kind};
use serde_json::json;

use crate::made::{METADATA, Repo, refused, trusted};

/// A repository at version 2 of all but the root, and a store that has seen
/// it.
fn seen() -> (Repo, FakeKv) {
    let mut repo = Repo::new();
    repo.publish(&["targets", "snapshot", "timestamp"]);
    let store = FakeKv::default();
    repo.renew(&store).unwrap();
    (repo, store)
}

const SEEN: [Option<u64>; 4] = [Some(1), Some(2), Some(2), Some(2)];

/// The timestamp of version 1 is served again.
fn replayed(repo: &mut Repo) {
    repo.role("timestamp")["version"] = json!(1);
    repo.publish_as_it_is("timestamp");
}

#[test]
fn an_older_timestamp_is_a_rollback() {
    let (mut repo, store) = seen();
    replayed(&mut repo);
    assert_eq!(
        refused(repo.renew(&store)),
        Some((File::Timestamp, Kind::Rollback))
    );
    assert_eq!(trusted(&store), SEEN);
}

/// Why the store's reads have to be current: over one that answers what was
/// there before the last write, the older file is taken for the latest.
#[test]
fn a_store_that_lags_would_let_a_rollback_by() {
    fn rolled_back(store: impl Kv + Current) -> Option<(File, Kind)> {
        let mut repo = Repo::new();
        // Twice, so that no read of the first writes is late any more.
        repo.renew(&store).unwrap();
        repo.renew(&store).unwrap();
        repo.publish(&["timestamp"]);
        repo.renew(&store).unwrap();
        replayed(&mut repo);
        refused(repo.renew(&store))
    }
    let current = rolled_back(FakeKv::default());
    assert_eq!(current, Some((File::Timestamp, Kind::Rollback)));
    assert_eq!(rolled_back(FalselyCurrent(LaggingKv::new(1))), None);
}

/// The first to say something at a version is the one that is trusted.
#[test]
fn a_timestamp_of_the_same_version_says_nothing_new() {
    let (mut repo, store) = seen();
    repo.role("timestamp")["meta"]["snapshot.json"]["version"] = json!(100);
    repo.publish_as_it_is("timestamp");
    repo.site.asked();
    assert_eq!(repo.renew(&store), Ok(()));
    assert_eq!(repo.site.asked().last().unwrap(), "metadata/timestamp.json");
}

#[test]
fn a_timestamp_that_lists_an_older_snapshot_is_a_rollback() {
    let (mut repo, store) = seen();
    repo.role("timestamp")["meta"]["snapshot.json"]["version"] = json!(1);
    repo.publish(&["timestamp"]);
    assert_eq!(
        refused(repo.renew(&store)),
        Some((File::Timestamp, Kind::Rollback))
    );
    assert_eq!(trusted(&store), SEEN);
}

#[test]
fn a_snapshot_that_lists_an_older_file_or_leaves_one_out_is_a_rollback() {
    let changes: [fn(&mut Repo); 2] = [
        |repo| repo.role("snapshot")["meta"]["other.json"]["version"] = json!(1),
        |repo| {
            let snapshot = repo.role("snapshot");
            snapshot["meta"]
                .as_object_mut()
                .unwrap()
                .remove("other.json");
        },
    ];
    for change in changes {
        let mut repo = Repo::new();
        repo.role("snapshot")["meta"]["other.json"] = json!({ "version": 2 });
        repo.publish(&["snapshot", "timestamp"]);
        let store = FakeKv::default();
        repo.renew(&store).unwrap();
        change(&mut repo);
        repo.publish(&["snapshot", "timestamp"]);
        assert_eq!(
            refused(repo.renew(&store)),
            Some((File::Snapshot, Kind::Rollback))
        );
        assert_eq!(trusted(&store), [Some(1), Some(3), Some(2), Some(1)]);
    }
}

#[test]
fn a_root_that_is_not_the_next_is_a_rollback() {
    for version in [1, 3] {
        let mut repo = Repo::new();
        let store = FakeKv::default();
        repo.role("root")["version"] = json!(version);
        let bytes = crate::made::file(&repo.roles["root"], &repo.keys["root"]);
        repo.site.serves(&format!("{METADATA}/2.root.json"), bytes);
        assert_eq!(
            refused(repo.renew(&store)),
            Some((File::Root, Kind::Rollback)),
            "{version}"
        );
        assert_eq!(trusted(&store), [Some(1), None, None, None]);
    }
}

#[test]
fn a_file_that_is_not_the_one_listed_is_a_mix() {
    for (name, file) in [("snapshot", File::Snapshot), ("targets", File::Targets)] {
        // By its version, in a repository that lists nothing else.
        let (mut repo, store) = seen();
        let older = repo.served(&repo.address(name));
        repo.publish(&["targets", "snapshot", "timestamp"]);
        repo.site.serves(&repo.address(name), older);
        assert_eq!(refused(repo.renew(&store)), Some((file, Kind::Mix)));

        // By its hash alone, the length being the one that is listed.
        repo.hashed = true;
        repo.publish(&["targets", "snapshot", "timestamp"]);
        let length = repo.served(&repo.address(name)).len();
        repo.site.serves(&repo.address(name), vec![b' '; length]);
        assert_eq!(refused(repo.renew(&store)), Some((file, Kind::Mix)));
    }
}

#[test]
fn a_file_shorter_than_it_is_listed_is_a_mix() {
    let mut repo = Repo::new();
    repo.role("timestamp")["meta"]["snapshot.json"] = json!({ "version": 1, "length": 100_000 });
    repo.publish(&["timestamp"]);
    assert_eq!(
        refused(repo.renew(FakeKv::default())),
        Some((File::Snapshot, Kind::Mix))
    );
}

#[test]
fn a_snapshot_without_the_targets_file_is_a_mix() {
    let mut repo = Repo::new();
    repo.role("snapshot")["meta"] = json!({});
    repo.publish(&["snapshot", "timestamp"]);
    assert_eq!(
        refused(repo.renew(FakeKv::default())),
        Some((File::Targets, Kind::Mix))
    );
}

/// What is kept is used only where it is what is listed: here one of the
/// version that is listed, and not of the hash.
#[test]
fn a_kept_file_that_is_not_the_one_listed_is_fetched_again() {
    let (mut repo, store) = seen();
    repo.role("snapshot")["note"] = json!("signed again");
    repo.hashed = true;
    repo.publish_as_it_is("snapshot");
    repo.publish(&["timestamp"]);
    repo.site.asked();
    assert_eq!(repo.renew(&store), Ok(()));
    assert_eq!(
        repo.site.asked().last().unwrap(),
        "metadata/2.snapshot.json"
    );
    // And kept in the place of the other.
    assert_eq!(repo.renew(&store), Ok(()));
    assert_eq!(repo.site.asked().last().unwrap(), "metadata/timestamp.json");
}

/// Whoever stole the timestamp's or the snapshot's key signed a version far
/// ahead. Other keys for either undo it, the old one among them or not: what
/// was kept of both is forgotten.
#[test]
fn other_keys_undo_a_version_far_ahead() {
    for (name, keys) in [("timestamp", [2, 12]), ("snapshot", [3, 13])] {
        let mut repo = Repo::new();
        let store = FakeKv::default();
        repo.role(name)["version"] = json!(100);
        repo.publish_as_it_is(name);
        repo.publish_as_it_is("timestamp");
        repo.renew(&store).unwrap();

        repo.role(name)["version"] = json!(2);
        repo.signed_by(name, &keys, 1);
        repo.publish(&["root"]);
        repo.publish_as_it_is(name);
        repo.publish(&["timestamp"]);
        assert_eq!(repo.renew(&store), Ok(()), "{name}");
    }
}

/// Where neither key moved, what is kept is kept: another key of the root
/// is no reason to forget what was seen.
#[test]
fn a_new_root_with_the_same_two_signers_forgets_nothing() {
    let (mut repo, store) = seen();
    repo.signed_by("targets", &[4, 14], 1);
    repo.publish(&["root"]);
    replayed(&mut repo);
    assert_eq!(
        refused(repo.renew(&store)),
        Some((File::Timestamp, Kind::Rollback))
    );
    assert_eq!(trusted(&store), [Some(2), Some(2), Some(2), Some(2)]);
}

/// The same of a targets file: what a stolen key signed far ahead is written
/// over once the snapshot has another signer, and not asked for each time.
#[test]
fn other_keys_of_the_snapshot_undo_a_targets_file_far_ahead() {
    let mut repo = Repo::new();
    let store = FakeKv::default();
    repo.role("targets")["version"] = json!(100);
    repo.publish_as_it_is("targets");
    repo.publish(&["snapshot", "timestamp"]);
    repo.renew(&store).unwrap();
    repo.role("targets")["version"] = json!(1);
    repo.signed_by("snapshot", &[13], 1);
    repo.publish_as_it_is("targets");
    repo.publish(&["root", "snapshot", "timestamp"]);
    repo.renew(&store).unwrap();
    assert_eq!(trusted(&store), [Some(2), Some(3), Some(3), Some(1)]);
    repo.site.asked();
    repo.renew(&store).unwrap();
    assert_eq!(repo.site.asked().last().unwrap(), "metadata/timestamp.json");
}
