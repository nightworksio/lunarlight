//! What is kept between two renewals, and a store that fails, holds what it
//! should not, or is written to by another.

use std::sync::Mutex;

use lunarlight_store::{Current, Kv, Pair, Stamped, StoreError, Versionstamp};
use lunarlight_testkit::{FakeKv, answered};
use lunarlight_tuf::{File, Kind, Limits};
use serde_json::json;

use crate::made::{NOW, Repo, at, file, key, refused, trusted};

/// Writes `bytes` over what `store` keeps of `name`.
fn overwrite(store: &impl Kv, name: &str, bytes: Vec<u8>) {
    let key = key(store, name).unwrap();
    let held = answered(store.get(&key)).unwrap().unwrap();
    let written = store.set_if(&key, bytes, held.map(|held| held.versionstamp));
    assert!(answered(written).unwrap().unwrap().is_some());
}

/// The files are kept byte for byte, as a hash of one is of its bytes.
#[test]
fn a_file_is_kept_as_it_was_served() {
    let repo = Repo::new();
    let address = repo.address("timestamp");
    let mut bytes = repo.served(&address);
    bytes.extend(b" \n");
    repo.site.serves(&address, bytes.clone());
    let store = FakeKv::default();
    repo.renew(&store).unwrap();
    let key = key(&store, "timestamp").unwrap();
    let held = answered(store.get(&key)).unwrap().unwrap();
    assert_eq!(held.unwrap().value, [b"1\n", bytes.as_slice()].concat());
}

/// What the store holds is held to its signatures again. What nobody
/// signed is as good as nothing, and never what a client is stuck on.
#[test]
fn what_is_kept_and_not_signed_is_not_trusted() {
    for name in ["root", "timestamp", "snapshot", "targets"] {
        let mut repo = Repo::new();
        repo.publish(&["root"]);
        let forged = {
            let mut said = repo.roles[name].clone();
            said["version"] = json!(100);
            file(&said, &[66])
        };
        for bytes in [b"no file".to_vec(), b"{}".to_vec(), forged] {
            let store = FakeKv::default();
            repo.renew(&store).unwrap();
            // By the root that is trusted, where that is said.
            let line = if name == "root" { "" } else { "2\n" };
            overwrite(&store, name, [line.as_bytes(), &bytes].concat());
            assert_eq!(repo.renew(&store), Ok(()), "{name}");
            assert_eq!(trusted(&store), [Some(2), Some(1), Some(1), Some(1)]);
        }
    }
}

/// An application that ships a later root than the store has starts from
/// it, though the one the store has does not lead there.
#[test]
fn a_first_root_later_than_the_kept_one_is_started_from() {
    let mut repo = Repo::new();
    let store = FakeKv::default();
    repo.role("timestamp")["version"] = json!(100);
    repo.publish_as_it_is("timestamp");
    repo.renew(&store).unwrap();
    repo.role("timestamp")["version"] = json!(1);
    repo.signed_by("root", &[31], 1);
    repo.signed_by("timestamp", &[2, 32], 1);
    repo.publish(&["root", "root"]);
    repo.publish_as_it_is("timestamp");
    let later = repo.served(&repo.address("root"));
    repo.site.asked();
    let renew = |repo: &Repo| {
        let client = repo.trusting(&later, &store);
        answered(client.renew(at(NOW))).unwrap().map(drop)
    };
    let renewed = renew(&repo);
    assert!(renewed.is_ok(), "{renewed:?}");
    assert_eq!(repo.site.asked().first().unwrap(), "metadata/4.root.json");
    assert_eq!(trusted(&store)[1..], [Some(1), Some(1), Some(1)]);

    // Handed in again it writes nothing.
    repo.publish(&["timestamp"]);
    assert_eq!(renew(&repo), Ok(()));
    let all = || answered(store.list(&[])).unwrap().unwrap();
    let before = all();
    assert_eq!(renew(&repo), Ok(()));
    assert!(before == all(), "something was written again");
    repo.role("timestamp")["version"] = json!(1);
    repo.publish_as_it_is("timestamp");
    let refusal = refused(renew(&repo));
    assert_eq!(refusal, Some((File::Timestamp, Kind::Rollback)));
    // An application with the root of before is not led on by the store.
    let refusal = refused(repo.renew(&store));
    assert_eq!(refusal, Some((File::Root, Kind::Signature)));
}

#[test]
fn a_target_is_fetched_once_while_it_is_what_is_listed() {
    let mut repo = Repo::new();
    let store = FakeKv::default();
    let fetched = |repo: &Repo| {
        let asked = repo.site.asked();
        asked
            .iter()
            .filter(|asked| asked.starts_with("targets/"))
            .count()
    };
    assert_eq!(
        repo.target(&store, "a.txt").as_deref(),
        Ok(&b"the first"[..])
    );
    assert_eq!(fetched(&repo), 1);
    assert_eq!(
        repo.target(&store, "a.txt").as_deref(),
        Ok(&b"the first"[..])
    );
    assert_eq!(fetched(&repo), 0);
    repo.has("targets", "a.txt", b"the second");
    repo.publish(&["targets", "snapshot", "timestamp"]);
    for times in [1, 0] {
        assert_eq!(
            repo.target(&store, "a.txt").as_deref(),
            Ok(&b"the second"[..])
        );
        assert_eq!(fetched(&repo), times);
    }

    // One longer than is kept is fetched each time.
    let store = FakeKv::default();
    for (bytes, times) in [(9, 1), (10, 0)] {
        repo.limits = Limits::new().kept(bytes);
        repo.target(&store, "a.txt").unwrap();
        fetched(&repo);
        repo.target(&store, "a.txt").unwrap();
        assert_eq!(fetched(&repo), times, "{bytes}");
    }
}

/// Each target is kept by its path, and none in the place of another.
#[test]
fn two_targets_are_kept_beside_each_other() {
    let mut repo = Repo::new();
    repo.has("targets", "b/a.txt", b"the other");
    repo.publish(&["targets", "snapshot", "timestamp"]);
    let store = FakeKv::default();
    for turn in 0..2 {
        for (path, bytes) in [("a.txt", &b"the first"[..]), ("b/a.txt", b"the other")] {
            repo.site.asked();
            assert_eq!(repo.target(&store, path).as_deref(), Ok(bytes));
            let last = repo.site.asked().pop().unwrap();
            assert_eq!(last.starts_with("targets/"), turn == 0, "{path}");
        }
    }
}

/// A target of no bytes is kept like any other, and nothing kept is not one.
#[test]
fn an_empty_target_is_a_target() {
    let mut repo = Repo::new();
    repo.has("targets", "none", b"");
    repo.publish(&["targets", "snapshot", "timestamp"]);
    let store = FakeKv::default();
    for asked in [true, false] {
        repo.site.asked();
        assert_eq!(repo.target(&store, "none").as_deref(), Ok(&b""[..]));
        let last = repo.site.asked().pop().unwrap();
        assert_eq!(last.starts_with("targets/"), asked);
    }
}

#[test]
fn a_client_keeps_everything_under_its_prefix() {
    let repo = Repo::new();
    let store = FakeKv::default();
    let prefix = || vec!["trust".to_owned(), "acme".to_owned()];
    let client = repo.trusting(&repo.first(), &store).under(prefix());
    answered(client.renew(at(NOW))).unwrap().unwrap();
    let others = answered(store.keys(&["tuf".to_owned()])).unwrap().unwrap();
    assert!(others.is_empty(), "{others:?}");
    let keys = answered(store.keys(&prefix())).unwrap().unwrap();
    assert_eq!(keys.len(), 3);
    let shown = format!("{client:?}");
    assert!(
        shown.starts_with("Client { repository: Repository {"),
        "{shown}"
    );
    assert!(shown.contains(r#"prefix: ["trust", "acme"]"#), "{shown}");
}

/// A store that fails each call after the first `left`.
struct Failing {
    kv: FakeKv,
    left: Mutex<usize>,
}

impl Failing {
    fn after(calls: usize) -> Self {
        Self {
            kv: FakeKv::default(),
            left: Mutex::new(calls),
        }
    }

    fn call(&self) -> Result<&FakeKv, StoreError> {
        let mut left = self.left.lock().unwrap();
        *left = left
            .checked_sub(1)
            .ok_or_else(|| StoreError::unavailable("it is away"))?;
        Ok(&self.kv)
    }
}

impl Current for Failing {}

impl Kv for Failing {
    async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
        self.call()?.get(key).await
    }

    async fn set_if(
        &self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> Result<Option<Versionstamp>, StoreError> {
        self.call()?.set_if(key, value, expected).await
    }

    async fn delete_if(&self, key: &[String], expected: Versionstamp) -> Result<bool, StoreError> {
        self.call()?.delete_if(key, expected).await
    }

    async fn list(&self, prefix: &[String]) -> Result<Vec<Pair>, StoreError> {
        self.call()?.list(prefix).await
    }
}

/// Wherever the store fails, the renewal says so, about the file it was at,
/// and the next goes on from what was kept.
#[test]
fn a_store_that_fails_ends_the_renewal_and_not_the_next() {
    let mut repo = Repo::new();
    repo.signed_by("timestamp", &[2, 12], 1);
    repo.publish(&["root"]);
    let mut files = Vec::new();
    for calls in 0.. {
        let failing = Failing::after(calls);
        let Err(error) = repo.target(&failing, "a.txt") else {
            break;
        };
        assert_eq!(error.reason(), Kind::Store);
        assert_eq!(error.store(), Some(&StoreError::unavailable("it is away")));
        assert_eq!(error.crypto(), None);
        files.push(error.file().unwrap());
        assert_eq!(repo.renew(&failing.kv), Ok(()), "after {calls}");
    }
    // The first, the one after it read and kept, and that there is no third.
    let mut expected = vec![File::Root; 3];
    for file in [File::Timestamp, File::Snapshot, File::Targets, File::Target] {
        expected.extend([file; 2]);
    }
    assert_eq!(files, expected);
}

/// A store something that is no client writes to first, each time.
struct Crowded(FakeKv);

impl Current for Crowded {}

impl Kv for Crowded {
    async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
        self.0.get(key).await
    }

    async fn set_if(
        &self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> Result<Option<Versionstamp>, StoreError> {
        let theirs = self.0.set_if(key, b"theirs".to_vec(), expected.clone());
        theirs.await?;
        self.0.set_if(key, value, expected).await
    }

    async fn delete_if(&self, key: &[String], expected: Versionstamp) -> Result<bool, StoreError> {
        self.0.delete_if(key, expected).await
    }

    async fn list(&self, prefix: &[String]) -> Result<Vec<Pair>, StoreError> {
        self.0.list(prefix).await
    }
}

/// What cannot be kept is not trusted: the next renewal would not know of
/// it.
#[test]
fn a_store_that_never_takes_a_file_ends_the_renewal() {
    for (names, file) in [(&[][..], File::Timestamp), (&["root"][..], File::Root)] {
        let mut repo = Repo::new();
        repo.publish(names);
        let error = repo.renew(Crowded(FakeKv::default())).unwrap_err();
        assert_eq!(
            error.store().unwrap().to_string(),
            StoreError::unavailable("others wrote to the same key first, each time").to_string()
        );
        assert_eq!(refused::<()>(Err(error)), Some((file, Kind::Store)));
    }
}
