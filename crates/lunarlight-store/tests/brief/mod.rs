//! A key-value store that writes shorter keys than the one it is over, which
//! then holds records under keys too long for it.

use lunarlight_store::{Kv, Pair, Stamped, StoreError, Together, Versionstamp, Write, key_held};
use lunarlight_testkit::FakeKv;

/// The most bytes of a key [`Brief`] writes.
const MOST: usize = 128;

/// The store it is over, whose keys are held to [`MOST`] where they are written.
pub struct Brief<'k>(pub &'k FakeKv);

impl Kv for Brief<'_> {
    async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
        self.0.get(key).await
    }

    async fn set_if(
        &self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> Result<Option<Versionstamp>, StoreError> {
        key_held(key, MOST)?;
        self.0.set_if(key, value, expected).await
    }

    async fn delete_if(&self, key: &[String], expected: Versionstamp) -> Result<bool, StoreError> {
        self.0.delete_if(key, expected).await
    }

    async fn list(&self, prefix: &[String]) -> Result<Vec<Pair>, StoreError> {
        self.0.list(prefix).await
    }

    fn together(&self) -> usize {
        self.0.together()
    }

    async fn write_together(&self, writes: Vec<Write>) -> Result<Together, StoreError> {
        Write::held(&writes, MOST, self.most_value())?;
        self.0.write_together(writes).await
    }

    fn most_key(&self) -> usize {
        MOST
    }
}
