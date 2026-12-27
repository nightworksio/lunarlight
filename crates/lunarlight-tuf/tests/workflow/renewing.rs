//! A renewal that goes well, what it asks for, and what ends one.

use lunarlight_testkit::FakeKv;
use lunarlight_tuf::{File, Kind, Limits};
use serde_json::json;

use crate::made::{LATER, METADATA, NOW, Repo, TARGETS, kept, refused, trusted};

#[test]
fn every_file_is_asked_for_once_in_its_order_and_kept() {
    let mut repo = Repo::new();
    repo.publish(&["root"]);
    let store = FakeKv::default();
    assert_eq!(repo.renew(&store), Ok(()));
    let asked = [
        "metadata/2.root.json",
        "metadata/3.root.json",
        "metadata/timestamp.json",
        "metadata/1.snapshot.json",
        "metadata/1.targets.json",
    ];
    assert_eq!(repo.site.asked(), asked);
    assert_eq!(trusted(&store), [Some(2), Some(1), Some(1), Some(1)]);

    // Nothing is new, so the root after the last and the timestamp alone
    // are asked for.
    assert_eq!(repo.renew(&store), Ok(()));
    assert_eq!(
        repo.site.asked(),
        ["metadata/3.root.json", "metadata/timestamp.json"]
    );
}

#[test]
fn a_repository_that_is_not_consistent_is_asked_by_name_alone() {
    let mut repo = Repo::new();
    repo.role("root")["consistent_snapshot"] = json!(false);
    repo.publish(&["root", "targets", "snapshot", "timestamp"]);
    repo.site.serves(&format!("{TARGETS}/a.txt"), "the first");
    let store = FakeKv::default();
    assert_eq!(
        repo.target(&store, "a.txt").as_deref(),
        Ok(&b"the first"[..])
    );
    let asked = [
        "metadata/2.root.json",
        "metadata/3.root.json",
        "metadata/timestamp.json",
        "metadata/snapshot.json",
        "metadata/targets.json",
        "targets/a.txt",
    ];
    assert_eq!(repo.site.asked(), asked);
}

/// A root need not say whether it is consistent, and then it is not.
#[test]
fn a_root_that_does_not_say_is_not_consistent() {
    let mut repo = Repo::new();
    let root = repo.role("root").as_object_mut().unwrap();
    root.remove("consistent_snapshot");
    repo.publish(&["root", "targets", "snapshot", "timestamp"]);
    assert_eq!(repo.renew(FakeKv::default()), Ok(()));
    assert_eq!(repo.site.asked().last().unwrap(), "metadata/targets.json");
}

#[test]
fn an_answer_that_is_not_a_file_ends_the_renewal_where_it_is() {
    for (address, status, file, kept) in [
        ("2.root", 500, File::Root, [Some(1), None, None, None]),
        (
            "timestamp",
            404,
            File::Timestamp,
            [Some(1), None, None, None],
        ),
        (
            "1.snapshot",
            404,
            File::Snapshot,
            [Some(1), Some(1), None, None],
        ),
        (
            "1.targets",
            403,
            File::Targets,
            [Some(1), Some(1), Some(1), None],
        ),
    ] {
        let repo = Repo::new();
        let store = FakeKv::default();
        repo.site
            .answers(&format!("{METADATA}/{address}.json"), status, "no");
        let error = repo.renew(&store).unwrap_err();
        assert_eq!((error.file(), error.reason()), (Some(file), Kind::Answered));
        assert_eq!(error.status(), Some(status));
        assert_eq!(trusted(&store), kept, "{address}");
    }
}

/// S3 answers 403 for what is not there to whoever may not list what is.
#[test]
fn the_last_root_is_the_one_before_the_first_that_is_not_there() {
    for status in [403, 404] {
        let repo = Repo::new();
        let after = format!("{METADATA}/2.root.json");
        repo.site.answers(&after, status, "no");
        assert_eq!(repo.renew(FakeKv::default()), Ok(()), "{status}");
    }
}

#[test]
fn a_file_longer_than_is_read_is_refused_at_its_own_bound() {
    let within = |limits: fn(Limits, usize) -> Limits, address: &str| {
        let mut repo = Repo::new();
        repo.publish(&["root", "targets", "snapshot", "timestamp"]);
        let length = repo.served(&format!("{METADATA}/{address}.json")).len();
        repo.limits = limits(Limits::new(), length);
        assert_eq!(repo.renew(FakeKv::default()), Ok(()), "{address}");
        repo.limits = limits(Limits::new(), length - 1);
        let error = repo.renew(FakeKv::default()).unwrap_err();
        assert_eq!(error.most(), Some(length - 1));
        refused::<()>(Err(error))
    };
    let long = |file| Some((file, Kind::TooLong));
    assert_eq!(within(Limits::root, "2.root"), long(File::Root));
    assert_eq!(
        within(Limits::timestamp, "timestamp"),
        long(File::Timestamp)
    );
    assert_eq!(within(Limits::snapshot, "2.snapshot"), long(File::Snapshot));
    assert_eq!(within(Limits::targets, "2.targets"), long(File::Targets));
}

/// The signed length is the bound of an endless file, below the limit's.
#[test]
fn a_file_is_read_no_further_than_it_is_listed() {
    let mut repo = Repo::new();
    repo.hashed = true;
    repo.publish(&["targets", "snapshot", "timestamp"]);
    let address = repo.address("snapshot");
    let mut endless = repo.served(&address);
    let length = endless.len();
    endless.extend([b' '; 100]);
    repo.site.serves(&address, endless);
    let error = repo.renew(FakeKv::default()).unwrap_err();
    assert_eq!(error.most(), Some(length));
    assert_eq!(
        refused::<()>(Err(error)),
        Some((File::Snapshot, Kind::TooLong))
    );
}

#[test]
fn more_roots_than_are_followed_at_a_time_are_followed_in_turns() {
    let mut repo = Repo::new();
    repo.publish(&["root", "root", "root"]);
    let store = FakeKv::default();
    repo.limits = Limits::new().roots(2);
    let error = repo.renew(&store).unwrap_err();
    assert_eq!(
        error.to_string(),
        "the root: more roots follow than are followed at a time; those followed are kept, and the next renewal goes on from there"
    );
    assert_eq!(
        refused::<()>(Err(error)),
        Some((File::Root, Kind::TooManyRoots))
    );
    assert_eq!(kept(&store, "root"), Some(3));
    assert_eq!(repo.renew(&store), Ok(()));
    assert_eq!(kept(&store, "root"), Some(4));

    // As many as are followed, and no more, are one renewal.
    repo.limits = Limits::new().roots(3);
    assert_eq!(repo.renew(FakeKv::default()), Ok(()));
}

#[test]
fn a_file_that_has_expired_is_refused_and_not_kept() {
    for (name, file, versions) in [
        (
            "timestamp",
            File::Timestamp,
            [Some(1), Some(1), Some(1), Some(1)],
        ),
        (
            "snapshot",
            File::Snapshot,
            [Some(1), Some(2), Some(1), Some(1)],
        ),
        (
            "targets",
            File::Targets,
            [Some(1), Some(2), Some(2), Some(1)],
        ),
    ] {
        let mut repo = Repo::new();
        let store = FakeKv::default();
        repo.renew(&store).unwrap();
        // It expires at the very moment of the renewal.
        repo.role(name)["expires"] = json!(NOW);
        repo.publish(&["targets", "snapshot", "timestamp"]);
        assert_eq!(refused(repo.renew(&store)), Some((file, Kind::Freeze)));
        assert_eq!(trusted(&store), versions, "{name}");
    }
}

/// The root that expired is kept, as the one after it is held to it.
#[test]
fn a_last_root_that_has_expired_is_refused_and_kept() {
    let mut repo = Repo::new();
    let store = FakeKv::default();
    repo.role("root")["expires"] = json!("2026-12-31T23:59:59Z");
    repo.publish(&["root"]);
    assert_eq!(
        refused(repo.renew(&store)),
        Some((File::Root, Kind::Freeze))
    );
    assert_eq!(trusted(&store), [Some(2), None, None, None]);
    repo.role("root")["expires"] = json!(LATER);
    repo.publish(&["root"]);
    assert_eq!(repo.renew(&store), Ok(()));
}

/// What is kept expires as what is fetched does.
#[test]
fn a_file_that_expired_since_it_was_kept_is_refused() {
    for (name, file) in [
        ("timestamp", File::Timestamp),
        ("snapshot", File::Snapshot),
        ("targets", File::Targets),
    ] {
        let mut repo = Repo::new();
        repo.role(name)["expires"] = json!("2027-02-01T00:00:00Z");
        repo.publish(&["targets", "snapshot", "timestamp"]);
        let store = FakeKv::default();
        assert_eq!(repo.renew(&store), Ok(()));
        let later = repo.renew_at(&store, "2027-02-01T00:00:00Z");
        assert_eq!(refused(later), Some((file, Kind::Freeze)), "{name}");
        assert_eq!(repo.renew_at(&store, "2027-01-31T23:59:59Z"), Ok(()));
    }
}
