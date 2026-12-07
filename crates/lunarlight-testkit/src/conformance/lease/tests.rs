use lunarlight_store::{Pair, Stamped, StoreError, Versionstamp};

use super::*;
use crate::FakeKv;
use crate::testing::{a_turn, finished};

/// A store in memory that lets every other runner take a turn after it
/// reads, so runners that ask at once each read before any of them writes,
/// and that writes, where `blind`, whatever the versionstamp.
struct Store {
    kv: FakeKv,
    blind: bool,
}

impl Store {
    fn new(blind: bool) -> Self {
        Self {
            kv: FakeKv::default(),
            blind,
        }
    }
}

impl Kv for Store {
    async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
        let read = self.kv.get(key).await;
        a_turn().await;
        read
    }

    async fn set_if(
        &self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> Result<Option<Versionstamp>, StoreError> {
        let expected = if self.blind {
            self.kv.get(key).await?.map(|stamped| stamped.versionstamp)
        } else {
            expected
        };
        self.kv.set_if(key, value, expected).await
    }

    async fn delete_if(&self, key: &[String], expected: Versionstamp) -> Result<bool, StoreError> {
        self.kv.delete_if(key, expected).await
    }

    async fn list(&self, prefix: &[String]) -> Result<Vec<Pair>, StoreError> {
        self.kv.list(prefix).await
    }
}

#[test]
fn a_lease_over_a_sound_store_passes_again_and_again() {
    let kv = FakeKv::default();
    for _ in 0..2 {
        assert_eq!(finished(lease_conformance().run(&kv)), Ok(()));
    }
    let interleaved = Store::new(false);
    assert_eq!(finished(lease_conformance().run(&interleaved)), Ok(()));
}

#[test]
fn a_store_that_writes_whatever_the_versionstamp_fails() {
    let failures = finished(lease_conformance().run(&Store::new(true))).unwrap_err();
    let told = failures.to_string();
    for case in [
        "a holder renews and releases its lease: a lease was renewed as it was before its renewal",
        "a lease past its time is taken over: the old holder renewed a lease taken over",
        "of runners that ask at once one holds the lease: other than one of them holds the lease",
        "of runners that take over at once one holds the lease: other than one of them took over the lease",
    ] {
        assert!(told.contains(case), "{told}");
    }
    assert!(
        !told.contains("one runner holds a lease at a time"),
        "{told}"
    );
}
