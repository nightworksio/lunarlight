//! A store that several clients write to, that a client stops in the middle
//! of writing to, and that somebody else wrote to.

use std::future::{Future, poll_fn, ready};
use std::pin::pin;
use std::sync::Mutex;
use std::task::{Context, Poll, Waker};

use lunarlight_crypto::{Algorithm, CryptoError, Material, Verifier, VerifyingKey};
use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_store::{Current, Kv, Pair, Stamped, StoreError, Versionstamp};
use lunarlight_testkit::{FakeKv, answered};
use lunarlight_tuf::{Client, Error, File, Kind, Repository};
use serde_json::{Value as Json, json};

use crate::made::{
    LATER, METADATA, NOW, Repo, Site, TARGETS, at, kept, key, listed, refused, signature, trusted,
    unlined,
};

/// Everything `store` holds.
fn all(store: &impl Kv) -> Vec<Pair> {
    answered(store.list(&[])).unwrap().unwrap()
}

/// Writes `bytes` over what `store` holds at `key`.
fn write(store: &impl Kv, key: &[String], bytes: Vec<u8>) {
    let held = answered(store.get(key)).unwrap().unwrap();
    let written = store.set_if(key, bytes, held.map(|held| held.versionstamp));
    assert!(answered(written).unwrap().unwrap().is_some());
}

/// Renews what `store` keeps from `site`, trusting `first`.
fn renew(site: &Site, first: &[u8], store: impl Kv + Current) -> Result<(), Error> {
    let repository = Repository::new(METADATA, TARGETS, first).unwrap();
    let client = Client::new(repository, site, store, RustCrypto::verifying());
    answered(client.renew(at(NOW))).unwrap().map(drop)
}

/// Another repository at the same address: every role has a key of its own,
/// and it is at its second root.
fn foreign() -> Repo {
    let mut repo = Repo::new();
    for name in ["root", "timestamp", "snapshot", "targets"] {
        repo.signed_by(name, &[66], 1);
    }
    repo.publish_as_it_is("root");
    repo.publish(&["root", "targets", "snapshot", "timestamp"]);
    repo
}

/// The roots that are kept are trusted as far as the first leads to them,
/// and by nobody's own word.
#[test]
fn a_kept_root_the_first_does_not_lead_to_is_not_trusted() {
    let (honest, foreign) = (Repo::new(), foreign());
    let store = FakeKv::default();
    foreign.renew(&store).unwrap();
    let refusal = refused(renew(&foreign.site, &honest.first(), &store));
    assert_eq!(refusal, Some((File::Root, Kind::Signature)));
}

/// The same where it is written to the very place the next root is kept.
#[test]
fn a_root_written_in_the_place_of_the_next_is_not_trusted() {
    let mut honest = Repo::new();
    honest.publish(&["root"]);
    let foreign = foreign();
    let store = FakeKv::default();
    honest.renew(&store).unwrap();
    let place = key(&store, "root").unwrap();
    let theirs = foreign.served(&foreign.address("root"));
    write(&store, &place, theirs.clone());
    let refusal = refused(renew(&foreign.site, &honest.first(), &store));
    assert_eq!(refusal, Some((File::Root, Kind::Signature)));
    // It is written over by the one the repository has.
    honest.renew(&store).unwrap();
    let held = answered(store.get(&place)).unwrap().unwrap().unwrap();
    assert_eq!(held.value, honest.served(&honest.address("root")));
}

/// Two repositories that have the same keys, at two addresses, share a
/// prefix and nothing below it.
#[test]
fn two_repositories_keep_nothing_of_each_other_s() {
    const OTHER: &str = "https://tuf.example/other";
    let mut repo = Repo::new();
    let other = repo.site.copied();
    for name in ["timestamp", "1.snapshot", "1.targets"] {
        let bytes = repo.served(&format!("{METADATA}/{name}.json"));
        other.serves(&format!("{OTHER}/{name}.json"), bytes);
    }
    let first = repo.first();
    repo.publish(&["targets", "snapshot", "timestamp"]);
    let store = FakeKv::default();
    for _ in 0..2 {
        assert_eq!(repo.renew(&store), Ok(()));
        let repository = Repository::new(OTHER, TARGETS, &first).unwrap();
        let client = Client::new(repository, &other, &store, RustCrypto::verifying());
        assert!(answered(client.renew(at(NOW))).unwrap().is_ok());
    }
    assert_eq!(all(&store).len(), 6);
}

/// A verifier that does not check the signatures of one key.
struct Without(Vec<u8>);

impl Verifier for Without {
    async fn verify(
        &self,
        algorithm: Algorithm,
        key: VerifyingKey<'_>,
        message: &[u8],
        signature: &[u8],
    ) -> Result<bool, CryptoError> {
        if let VerifyingKey::Public(public) = key
            && let Material::Ed25519(bytes) = public.material()
            && bytes[..] == self.0[..]
        {
            return Err(CryptoError::Unsupported { algorithm });
        }
        let verifier = RustCrypto::verifying();
        verifier.verify(algorithm, key, message, signature).await
    }
}

/// Renews what `store` keeps from `site`, trusting `first`, with a verifier
/// that does not check the key 21.
fn renew_without(site: &Site, first: &[u8], store: impl Kv + Current) -> Result<(), Error> {
    let public = listed(21)["keyval"]["public"].clone();
    let public = lunarlight_encoding::decode_hex(public.as_str().unwrap()).unwrap();
    let repository = Repository::new(METADATA, TARGETS, first).unwrap();
    let client = Client::new(repository, site, store, Without(public));
    answered(client.renew(at(NOW))).unwrap().map(drop)
}

/// What this client cannot check another one could, so it is not given up:
/// neither for an older root nor for an older timestamp.
#[test]
fn a_kept_file_that_cannot_be_checked_stays() {
    for (name, file) in [("root", File::Root), ("timestamp", File::Timestamp)] {
        let mut repo = Repo::new();
        repo.signed_by(name, &[1, 2, 21], 3);
        repo.keys.insert("root".to_owned(), vec![1, 2, 21]);
        repo.publish(&["root", "timestamp"]);
        let store = FakeKv::default();
        repo.renew(&store).unwrap();
        let before = all(&store);
        let refusal = refused(renew_without(&repo.site, &repo.first(), &store));
        assert_eq!(refusal, Some((file, Kind::Unverifiable)));
        assert!(all(&store) == before, "{name}: something was written");
    }
}

/// A root that is kept and cannot be checked is there, whatever the
/// repository says: nobody stays at the one before it.
#[test]
fn a_kept_root_that_cannot_be_checked_is_not_gone_back_from() {
    let mut repo = Repo::new();
    let old = repo.site.copied();
    let first = repo.first();
    repo.signed_by("root", &[1, 21], 2);
    repo.publish(&["root"]);
    let store = FakeKv::default();
    repo.renew(&store).unwrap();
    let before = all(&store);
    let refusal = refused(renew_without(&old, &first, &store));
    assert_eq!(refusal, Some((File::Root, Kind::Unverifiable)));
    // One of the same version that can be checked is used, and the other is
    // left to whoever can check that one.
    repo.signed_by("root", &[1], 1);
    repo.publish_as_it_is("root");
    assert_eq!(renew_without(&repo.site, &first, &store), Ok(()));
    assert!(all(&store) == before, "something was written");
}

/// The keys of a targets file change under the same signers of the
/// snapshot. The one that is kept was signed by a key this client checks,
/// which signs no more, and by one it does not. It is no reason to stop.
#[test]
fn a_kept_file_that_cannot_be_checked_is_passed_over() {
    let mut repo = Repo::new();
    repo.signed_by("targets", &[4, 21], 1);
    repo.publish(&["root", "targets", "snapshot", "timestamp"]);
    let store = FakeKv::default();
    let first = repo.first();
    assert_eq!(renew_without(&repo.site, &first, &store), Ok(()));
    repo.signed_by("targets", &[21, 14], 1);
    repo.keys.insert("targets".to_owned(), vec![14]);
    repo.publish(&["root", "targets", "snapshot", "timestamp"]);
    assert_eq!(renew_without(&repo.site, &first, &store), Ok(()));
    assert_eq!(trusted(&store), [Some(3), Some(3), Some(3), Some(3)]);
}

/// Its version still bounds what is taken: an older timestamp, by a key
/// this client checks, is a rollback, and one of its version or a later one
/// is not.
#[test]
fn a_kept_file_that_cannot_be_checked_still_tells_a_rollback() {
    let mut repo = Repo::new();
    repo.signed_by("timestamp", &[2, 21], 1);
    repo.publish(&["root"]);
    let first = repo.first();
    repo.keys.insert("timestamp".to_owned(), vec![21]);
    repo.role("timestamp")["version"] = json!(5);
    repo.publish_as_it_is("timestamp");
    let store = FakeKv::default();
    repo.renew(&store).unwrap();
    repo.keys.insert("timestamp".to_owned(), vec![2]);
    for (version, expected) in [
        (4, Some((File::Timestamp, Kind::Rollback))),
        (5, None),
        (6, None),
    ] {
        repo.role("timestamp")["version"] = json!(version);
        repo.publish_as_it_is("timestamp");
        let refusal = refused(renew_without(&repo.site, &first, &store));
        assert_eq!(refusal, expected, "{version}");
        assert_eq!(kept(&store, "timestamp"), Some(version.max(5)));
        // The one that could be checked is what is used and kept.
        let place = key(&store, "timestamp").unwrap();
        let held = answered(store.get(&place)).unwrap().unwrap().unwrap();
        let served = repo.served(&repo.address("timestamp"));
        assert_eq!(unlined(&held.value) == served, refusal.is_none());
    }
}

/// A store that takes as many writes as are left, and no more.
struct Stopped {
    kv: FakeKv,
    left: Mutex<usize>,
}

impl Stopped {
    fn write(&self) -> Result<&FakeKv, StoreError> {
        let mut left = self.left.lock().unwrap();
        *left = left
            .checked_sub(1)
            .ok_or_else(|| StoreError::unavailable("it stopped"))?;
        Ok(&self.kv)
    }
}

impl Current for Stopped {}

impl Kv for Stopped {
    async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
        self.kv.get(key).await
    }

    async fn set_if(
        &self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> Result<Option<Versionstamp>, StoreError> {
        self.write()?.set_if(key, value, expected).await
    }

    async fn delete_if(&self, key: &[String], expected: Versionstamp) -> Result<bool, StoreError> {
        self.write()?.delete_if(key, expected).await
    }

    async fn list(&self, prefix: &[String]) -> Result<Vec<Pair>, StoreError> {
        self.kv.list(prefix).await
    }
}

/// A root gives the timestamp another key, and the client stops after each
/// of its writes in turn. Whoever then serves the old root and the oldest
/// timestamp is refused, whatever was written, and the repository is not.
#[test]
fn a_client_that_stops_after_any_write_has_forgotten_nothing() {
    let mut repo = Repo::new();
    let old = repo.site.copied();
    let first = repo.first();
    repo.publish(&["targets", "snapshot", "timestamp"]);
    let seen = repo.site.copied();
    repo.signed_by("timestamp", &[12], 1);
    repo.publish(&["root", "targets", "snapshot", "timestamp"]);
    for writes in 0.. {
        let store = Stopped {
            kv: FakeKv::default(),
            left: Mutex::new(writes),
        };
        renew(&seen, &first, &store.kv).unwrap();
        let stopped = renew(&repo.site, &first, &store);
        let refusal = refused(renew(&old, &first, &store.kv));
        let expected = if writes == 0 {
            Kind::Rollback
        } else {
            Kind::Signature
        };
        assert_eq!(refusal, Some((File::Timestamp, expected)), "{writes}");
        assert_eq!(renew(&repo.site, &first, &store.kv), Ok(()), "{writes}");
        if stopped.is_ok() {
            assert_eq!(writes, 4, "a root, a timestamp, a snapshot, targets");
            break;
        }
    }
}

/// The turns of two clients: at each, whether the second goes on.
#[derive(Default)]
struct Turns {
    second: Vec<bool>,
    taken: usize,
}

impl Turns {
    fn next(&mut self) -> bool {
        if self.taken == self.second.len() {
            self.second.push(false);
        }
        self.taken += 1;
        self.second[self.taken - 1]
    }

    /// Runs both to their ends by these turns.
    fn run<A, B>(
        &mut self,
        first: impl Future<Output = A>,
        second: impl Future<Output = B>,
    ) -> (A, B) {
        let (mut first, mut second) = (pin!(first), pin!(second));
        let (mut one, mut two) = (None, None);
        let mut context = Context::from_waker(Waker::noop());
        while one.is_none() || two.is_none() {
            let turn = one.is_some() || (two.is_none() && self.next());
            if turn {
                if let Poll::Ready(answer) = second.as_mut().poll(&mut context) {
                    two = Some(answer);
                }
            } else if let Poll::Ready(answer) = first.as_mut().poll(&mut context) {
                one = Some(answer);
            }
        }
        (one.unwrap(), two.unwrap())
    }
}

/// Asks `check` once for every order there is of two clients' turns, and
/// answers how many there are.
fn in_every_order(mut check: impl FnMut(&mut Turns)) -> usize {
    let mut turns = Turns::default();
    for orders in 1.. {
        turns.taken = 0;
        check(&mut turns);
        while turns.second.last() == Some(&true) {
            turns.second.pop();
        }
        match turns.second.last_mut() {
            Some(last) => *last = true,
            None => return orders,
        }
    }
    unreachable!("it returns once there is no other order")
}

/// A store whose client waits for its turn before each write, and before it
/// reads the timestamp. No write puts an older file in a newer one's place.
struct Shared<'a>(&'a FakeKv);

impl Shared<'_> {
    async fn turn(&self) {
        let mut waited = false;
        poll_fn(|_| {
            if std::mem::replace(&mut waited, true) {
                Poll::Ready(())
            } else {
                Poll::Pending
            }
        })
        .await;
    }
}

fn version(bytes: &[u8]) -> u64 {
    let file: Json = serde_json::from_slice(unlined(bytes)).unwrap();
    file["signed"]["version"].as_u64().unwrap()
}

impl Current for Shared<'_> {}

impl Kv for Shared<'_> {
    async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
        if key.iter().any(|part| part == "timestamp") {
            self.turn().await;
        }
        self.0.get(key).await
    }

    async fn set_if(
        &self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> Result<Option<Versionstamp>, StoreError> {
        self.turn().await;
        let before = self.0.get(key).await?;
        let version_of = version(&value);
        let written = self.0.set_if(key, value, expected).await?;
        if let (Some(before), Some(_)) = (before, &written) {
            assert!(version(&before.value) <= version_of, "it went back");
        }
        Ok(written)
    }

    async fn delete_if(&self, key: &[String], expected: Versionstamp) -> Result<bool, StoreError> {
        self.turn().await;
        self.0.delete_if(key, expected).await
    }

    async fn list(&self, prefix: &[String]) -> Result<Vec<Pair>, StoreError> {
        self.0.list(prefix).await
    }
}

/// A verifier that takes every signature: what is asked here is the order.
struct Taking;

impl Verifier for Taking {
    fn verify(
        &self,
        _: Algorithm,
        _: VerifyingKey<'_>,
        _: &[u8],
        _: &[u8],
    ) -> impl Future<Output = Result<bool, CryptoError>> + Send {
        ready(Ok(true))
    }
}

/// Two clients of one store, the second served an older timestamp than the
/// first. Whatever the order they write in, each has what it asked for, or
/// is told that what it was served is older than what is kept. The newest of
/// everything is what is kept after them.
#[test]
fn two_clients_never_take_what_is_kept_back() {
    // The root stays, or gives the timestamp another key first.
    for roots in [0, 1] {
        let mut repo = Repo::new();
        let first = repo.first();
        let base = FakeKv::default();
        repo.renew(&base).unwrap();
        repo.signed_by("timestamp", &[2, 12], 1);
        repo.publish(&["root"][..roots]);
        repo.publish(&["targets", "snapshot", "timestamp"]);
        let older = repo.served(&repo.address("timestamp"));
        repo.publish(&["targets", "snapshot", "timestamp"]);
        let lagging = repo.site.copied();
        lagging.serves(&repo.address("timestamp"), older);

        let mut taken = [0; 2];
        let orders = in_every_order(|turns| {
            let store = FakeKv::default();
            for pair in all(&base) {
                write(&store, &pair.key, pair.value);
            }
            let client = |site| {
                let repository = Repository::new(METADATA, TARGETS, &first).unwrap();
                Client::new(repository, site, Shared(&store), Taking)
            };
            let (one, two) = (client(&repo.site), client(&lagging));
            let both = turns.run(one.renew(at(NOW)), two.renew(at(NOW)));
            assert!(both.0.is_ok(), "{:?}", both.0);
            // Where the first was done before the second looked.
            let rollback = Some((File::Timestamp, Kind::Rollback));
            let second = refused(both.1.map(drop));
            assert!(second.is_none() || second == rollback, "{second:?}");
            taken[usize::from(second.is_none())] += 1;
            let root = u64::try_from(roots).unwrap() + 1;
            let newest = [Some(root), Some(3), Some(3), Some(3)];
            assert_eq!(trusted(&store), newest);
            let repository = Repository::new(METADATA, TARGETS, &first).unwrap();
            let after = Client::new(repository, &lagging, &store, Taking);
            let refusal = refused(answered(after.renew(at(NOW))).unwrap());
            assert_eq!(refusal, Some((File::Timestamp, Kind::Rollback)));
        });
        assert!(orders > 100, "{orders}");
        assert!(taken.iter().all(|orders| *orders > 10), "{taken:?}");
    }
}

/// A store in which another client keeps a later timestamp before each time
/// this one reads it, but the first.
struct Rising {
    kv: FakeKv,
    /// The timestamps, the latest first.
    later: Mutex<Vec<Vec<u8>>>,
}

impl Current for Rising {}

impl Kv for Rising {
    async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
        let held = self.kv.get(key).await?;
        if held.is_none() || !key.iter().any(|part| part == "timestamp") {
            return Ok(held);
        }
        let file = self.later.lock().unwrap().pop().unwrap();
        let value = [b"1\n", file.as_slice()].concat();
        let versionstamp = Versionstamp("theirs".to_owned());
        Ok(Some(Stamped {
            value,
            versionstamp,
        }))
    }

    async fn set_if(
        &self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> Result<Option<Versionstamp>, StoreError> {
        self.kv.set_if(key, value, expected).await
    }

    async fn delete_if(&self, key: &[String], expected: Versionstamp) -> Result<bool, StoreError> {
        self.kv.delete_if(key, expected).await
    }

    async fn list(&self, prefix: &[String]) -> Result<Vec<Pair>, StoreError> {
        self.kv.list(prefix).await
    }
}

/// A snapshot that is not there is asked for once, and once more for each
/// later timestamp another client kept, up to a bound.
#[test]
fn a_later_timestamp_is_gone_on_from_and_not_without_end() {
    let mut repo = Repo::new();
    let address = repo.address("snapshot");
    repo.site.answers(&address, 404, "no");
    let snapshots = |repo: &Repo| {
        let asked = repo.site.asked();
        asked
            .iter()
            .filter(|asked| asked.contains("snapshot"))
            .count()
    };
    let gone = Some((File::Snapshot, Kind::Answered));
    let store = FakeKv::default();
    assert_eq!(refused(repo.renew(&store)), gone);
    assert_eq!(snapshots(&repo), 1);
    assert_eq!(kept(&store, "timestamp"), Some(1));

    let served = repo.served(&repo.address("timestamp"));
    let mut later = Vec::new();
    for _ in 0..20 {
        repo.publish(&["timestamp"]);
        later.push(repo.served(&repo.address("timestamp")));
    }
    later.reverse();
    repo.site.serves(&repo.address("timestamp"), served);
    let store = Rising {
        kv: FakeKv::default(),
        later: Mutex::new(later),
    };
    assert_eq!(refused(repo.renew(&store)), gone);
    assert_eq!(snapshots(&repo), 16);
}

/// The snapshot's key moved alone, and a client that has not seen it writes
/// after one that has: what it writes is not what the other reads.
#[test]
fn a_client_at_an_older_root_does_not_undo_a_new_one() {
    let mut repo = Repo::new();
    let store = FakeKv::default();
    repo.role("timestamp")["version"] = json!(100);
    repo.publish_as_it_is("timestamp");
    let stolen = repo.site.copied();
    let first = repo.first();

    repo.role("timestamp")["version"] = json!(1);
    repo.signed_by("snapshot", &[13], 1);
    repo.publish(&["root", "snapshot", "timestamp"]);
    let second = repo.served(&repo.address("root"));
    renew(&repo.site, &second, &store).unwrap();
    // It has the first root alone, and is kept from the second.
    renew(&stolen, &first, &store).unwrap();
    assert_eq!(renew(&repo.site, &second, &store), Ok(()));
    assert_eq!(renew(&repo.site, &first, &store), Ok(()));
}

/// Another client's clock was read before this one's, and what it kept has
/// expired by this one's.
#[test]
fn a_later_timestamp_is_held_to_this_renewal_s_moment() {
    let mut repo = Repo::new();
    let store = FakeKv::default();
    let served = repo.served(&repo.address("timestamp"));
    // The snapshot it lists is there, and the one that is served lists
    // another.
    repo.role("timestamp")["expires"] = json!(NOW);
    repo.publish(&["snapshot", "timestamp"]);
    let theirs = repo.served(&repo.address("timestamp"));
    repo.role("timestamp")["expires"] = json!(LATER);
    repo.site.serves(&repo.address("timestamp"), served);
    repo.site
        .answers(&format!("{METADATA}/1.snapshot.json"), 404, "no");
    let store = Rising {
        kv: store,
        later: Mutex::new(vec![theirs]),
    };
    let refusal = refused(repo.renew(&store));
    assert_eq!(refusal, Some((File::Timestamp, Kind::Freeze)));
}

/// Signers that a later root gives back find nothing of what was kept
/// before they went, the version far ahead that was why among it.
#[test]
fn signers_that_return_find_nothing_of_theirs() {
    let mut repo = Repo::new();
    let first = repo.first();
    let store = FakeKv::default();
    repo.role("timestamp")["version"] = json!(1000);
    repo.publish_as_it_is("timestamp");
    repo.renew(&store).unwrap();
    repo.role("timestamp")["version"] = json!(1);
    repo.signed_by("timestamp", &[2, 12], 1);
    repo.publish(&["root"]);
    repo.signed_by("timestamp", &[2], 1);
    repo.publish(&["root", "targets", "snapshot", "timestamp"]);
    let second = repo.site.copied();
    repo.publish(&["timestamp"]);
    assert_eq!(repo.renew(&store), Ok(()));
    assert_eq!(trusted(&store), [Some(3), Some(3), Some(2), Some(2)]);

    // What is kept since they returned is kept: from whoever begins at the
    // root before, or at the last one.
    let last = repo.served(&repo.address("root"));
    for first in [&first, &last] {
        let refusal = refused(renew(&second, first, &store));
        assert_eq!(refusal, Some((File::Timestamp, Kind::Rollback)));
    }
}

/// A repository that hides the later roots from a client is found out by
/// what another client kept. That one's file is not written over, though it
/// has the same signers: whoever has the later root would not know this one
/// for theirs, and forget.
#[test]
fn a_file_taken_by_a_later_root_says_that_there_is_one() {
    let mut repo = Repo::new();
    let first = repo.first();
    let lagging = repo.site.copied();
    repo.signed_by("timestamp", &[2, 12], 1);
    repo.publish(&["root"]);
    repo.signed_by("timestamp", &[2], 1);
    repo.publish(&["root", "timestamp"]);
    let oldest = repo.site.copied();
    repo.publish(&["timestamp"]);
    let last = repo.served(&repo.address("root"));
    let store = FakeKv::default();
    // It began at the last root, so it kept no root.
    renew(&repo.site, &last, &store).unwrap();
    let before = all(&store);
    repo.publish(&["timestamp"]);
    let address = repo.address("timestamp");
    lagging.serves(&address, repo.served(&address));
    let hidden = refused(renew(&lagging, &first, &store));
    assert_eq!(hidden, Some((File::Root, Kind::Rollback)));
    assert!(all(&store) == before, "something was written");
    let refusal = refused(renew(&oldest, &first, &store));
    assert_eq!(refusal, Some((File::Timestamp, Kind::Rollback)));
}

/// The same, but that the other client goes on to the later root while this
/// one renews, and keeps it. This one goes on from it too, and what it
/// answered from is what is kept, whatever the order.
#[test]
fn a_root_another_client_keeps_meanwhile_is_gone_on_from() {
    let mut repo = Repo::new();
    let first = repo.first();
    let behind = repo.site.copied();
    repo.publish(&["root", "timestamp"]);
    let ahead = repo.site.copied();
    repo.publish(&["timestamp"]);
    let address = repo.address("timestamp");
    behind.serves(&address, repo.served(&address));
    let orders = in_every_order(|turns| {
        let store = FakeKv::default();
        let client = |site| {
            let repository = Repository::new(METADATA, TARGETS, &first).unwrap();
            Client::new(repository, site, Shared(&store), Taking)
        };
        let (one, two) = (client(&behind), client(&ahead));
        let both = turns.run(one.renew(at(NOW)), two.renew(at(NOW)));
        assert!(both.0.is_ok(), "{:?}", both.0);
        let second = refused(both.1.map(drop));
        let rollback = Some((File::Timestamp, Kind::Rollback));
        assert!(second.is_none() || second == rollback, "{second:?}");
        assert_eq!(kept(&store, "timestamp"), Some(3));
    });
    assert!(orders > 100, "{orders}");
}

/// A root that is signed once more, or written another way, is the same
/// root, and leads to the same next one.
#[test]
fn the_chain_hangs_on_what_a_root_says() {
    let mut repo = Repo::new();
    let mut again: Json = serde_json::from_slice(&repo.first()).unwrap();
    let signatures = again["signatures"].as_array_mut().unwrap();
    signatures.push(signature(77, &repo.roles["root"]));
    let again = format!("{again:#}\n");
    repo.signed_by("timestamp", &[12], 1);
    repo.publish(&["root", "timestamp"]);
    let store = FakeKv::default();
    repo.renew(&store).unwrap();
    // The repository has the second root no more, and its timestamp's key
    // is known from there alone.
    repo.site
        .answers(&format!("{METADATA}/2.root.json"), 404, "no");
    assert_eq!(renew(&repo.site, again.as_bytes(), &store), Ok(()));
}

/// A store in which another client keeps a timestamp just before this one
/// does.
struct Overtaken {
    kv: FakeKv,
    theirs: Mutex<Option<Vec<u8>>>,
}

impl Current for Overtaken {}

impl Kv for Overtaken {
    async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
        self.kv.get(key).await
    }

    async fn set_if(
        &self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> Result<Option<Versionstamp>, StoreError> {
        if key.iter().any(|part| part == "timestamp") {
            let theirs = self.theirs.lock().unwrap().take();
            if let Some(theirs) = theirs {
                let theirs = [b"1\n", theirs.as_slice()].concat();
                self.kv.set_if(key, theirs, expected.clone()).await?;
            }
        }
        self.kv.set_if(key, value, expected).await
    }

    async fn delete_if(&self, key: &[String], expected: Versionstamp) -> Result<bool, StoreError> {
        self.kv.delete_if(key, expected).await
    }

    async fn list(&self, prefix: &[String]) -> Result<Vec<Pair>, StoreError> {
        self.kv.list(prefix).await
    }
}

/// Whoever is served a file while another keeps a later one was not rolled
/// back: the later one is used, and the snapshot it lists.
#[test]
fn a_later_timestamp_kept_just_before_is_used() {
    let mut repo = Repo::new();
    let served = repo.served(&repo.address("timestamp"));
    repo.publish(&["targets", "snapshot", "timestamp"]);
    let address = repo.address("timestamp");
    let theirs = repo.served(&address);
    repo.site.serves(&address, served);
    let store = Overtaken {
        kv: FakeKv::default(),
        theirs: Mutex::new(Some(theirs)),
    };
    assert_eq!(repo.renew(&store), Ok(()));
    assert_eq!(trusted(&store), [Some(1), Some(2), Some(2), Some(2)]);
}
