//! A key-value store in memory written wrong in one way, which a suite over
//! stores must fail, for the tests of the suites that stand on `Kv`.

use lunarlight_store::{Current, Kv, Pair, Stamped, StoreError, Versionstamp};

use crate::{FakeKv, a_turn};

/// One way a store is written wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Flaw {
    /// It writes whatever the versionstamp.
    WritesBlindly,
    /// It makes no key at all.
    NeverMakes,
    /// It replaces no value at all.
    NeverReplaces,
    /// It deletes nothing at all.
    NeverDeletes,
    /// It deletes a key whatever its versionstamp. A queue deletes only what it
    /// read last, so no case of its suite tells.
    #[cfg(any(feature = "lease", feature = "limit"))]
    DeletesBlindly,
    /// It deletes a key by leaving it empty.
    LeavesItEmpty,
    /// It lists nothing under any prefix.
    ListsNothing,
}

/// A store in memory that lets every other runner take a turn after it
/// reads, so runners that ask at once each read before any of them writes,
/// with the flaw it has, if any.
pub(crate) struct Store {
    kv: FakeKv,
    flaw: Option<Flaw>,
}

impl Store {
    pub(crate) fn new(flaw: Option<Flaw>) -> Self {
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

/// Whatever its flaw, it reads what is there.
impl Current for Store {}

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
            #[cfg(any(feature = "lease", feature = "limit"))]
            Some(Flaw::DeletesBlindly) => match self.current(key).await? {
                Some(current) => self.kv.delete_if(key, current).await,
                None => Ok(false),
            },
            _ => self.kv.delete_if(key, expected).await,
        }
    }

    async fn list(&self, prefix: &[String]) -> Result<Vec<Pair>, StoreError> {
        if self.is(Flaw::ListsNothing) {
            return Ok(Vec::new());
        }
        self.kv.list(prefix).await
    }
}
