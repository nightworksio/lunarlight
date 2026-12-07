use lunarlight_store::{Pair, Stamped, StoreError, Versionstamp};

use super::*;
use crate::FakeKv;
use crate::testing::{a_turn, finished};

/// One way a store is written wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Flaw {
    /// It writes whatever the versionstamp.
    WritesBlindly,
    /// It makes no key at all.
    NeverMakes,
    /// It replaces no value at all.
    NeverReplaces,
    /// It deletes nothing at all.
    NeverDeletes,
    /// It deletes a key whatever its versionstamp.
    DeletesBlindly,
    /// It deletes a key by leaving it empty.
    LeavesItEmpty,
}

/// A store in memory that lets every other runner take a turn after it
/// reads, so runners that ask at once each read before any of them writes,
/// with the flaw it has, if any.
struct Store {
    kv: FakeKv,
    flaw: Option<Flaw>,
}

impl Store {
    fn new(flaw: Option<Flaw>) -> Self {
        Self {
            kv: FakeKv::default(),
            flaw,
        }
    }

    fn is(&self, flaw: Flaw) -> bool {
        self.flaw == Some(flaw)
    }

    /// The versionstamp the store has `key` at, whatever the caller knows.
    async fn current(&self, key: &[String]) -> Result<Option<Versionstamp>, StoreError> {
        Ok(self.kv.get(key).await?.map(|stamped| stamped.versionstamp))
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
        let refused = match expected {
            None => self.is(Flaw::NeverMakes),
            Some(_) => self.is(Flaw::NeverReplaces),
        };
        if refused {
            return Ok(None);
        }
        let expected = if self.is(Flaw::WritesBlindly) {
            self.current(key).await?
        } else {
            expected
        };
        self.kv.set_if(key, value, expected).await
    }

    async fn delete_if(&self, key: &[String], expected: Versionstamp) -> Result<bool, StoreError> {
        match self.flaw {
            Some(Flaw::NeverDeletes) => Ok(false),
            Some(Flaw::LeavesItEmpty) => {
                let emptied = self.kv.set_if(key, vec![], Some(expected)).await?;
                Ok(emptied.is_some())
            }
            Some(Flaw::DeletesBlindly) => match self.current(key).await? {
                Some(current) => self.kv.delete_if(key, current).await,
                None => Ok(false),
            },
            _ => self.kv.delete_if(key, expected).await,
        }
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
    let interleaved = Store::new(None);
    assert_eq!(finished(lease_conformance().run(&interleaved)), Ok(()));
}

/// Each flaw fails exactly the cases it is named with, and each for the
/// reason it is named with.
#[test]
fn each_flaw_fails_the_case_that_is_about_it() {
    let nobody = "a lease nobody held was not taken";
    for (flaw, fails) in [
        (
            Flaw::WritesBlindly,
            &[
                (
                    "a holder renews and releases its lease",
                    "a lease was renewed as it was before its renewal",
                ),
                (
                    "a lease past its time is taken over",
                    "the old holder renewed a lease taken over",
                ),
                (
                    "of runners that ask at once one holds the lease",
                    "other than one of them holds the lease",
                ),
                (
                    "of runners that take over at once one holds the lease",
                    "other than one of them took over the lease",
                ),
            ][..],
        ),
        (
            Flaw::NeverMakes,
            &[
                ("one runner holds a lease at a time", nobody),
                ("a holder renews and releases its lease", nobody),
                ("a lease past its time is taken over", nobody),
                (
                    "of runners that ask at once one holds the lease",
                    "other than one of them holds the lease",
                ),
                (
                    "of runners that take over at once one holds the lease",
                    nobody,
                ),
            ],
        ),
        (
            Flaw::NeverReplaces,
            &[
                (
                    "a holder renews and releases its lease",
                    "its holder did not renew a lease",
                ),
                (
                    "a lease past its time is taken over",
                    "a lease past its time was not taken over",
                ),
                (
                    "of runners that take over at once one holds the lease",
                    "other than one of them took over the lease",
                ),
            ],
        ),
        (
            Flaw::NeverDeletes,
            &[(
                "a holder renews and releases its lease",
                "its holder did not release a lease",
            )],
        ),
        (
            Flaw::DeletesBlindly,
            &[(
                "a lease past its time is taken over",
                "the old holder released a lease taken over",
            )],
        ),
        (
            Flaw::LeavesItEmpty,
            &[(
                "a holder renews and releases its lease",
                "a released lease was not taken",
            )],
        ),
    ] {
        let failures = finished(lease_conformance().run(&Store::new(Some(flaw)))).unwrap_err();
        let cases: Vec<&str> = fails.iter().map(|(case, _)| *case).collect();
        assert_eq!(failures.cases().collect::<Vec<_>>(), cases, "{flaw:?}");
        let told = failures.to_string();
        for (case, why) in fails {
            assert!(
                told.contains(&format!("\n- {case}: {why}")),
                "{flaw:?}: {told}"
            );
        }
    }
}
