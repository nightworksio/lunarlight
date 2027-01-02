//! A store that fails for a while and says less of itself once it is back.

use std::sync::atomic::{AtomicUsize, Ordering};

use lunarlight_store::{Kv, Pair, Stamped, StoreError, Versionstamp};

use super::super::records;
use crate::FakeKv;
use crate::testing::finished;

/// A store in memory that, once it was asked how many keys it writes
/// together, does not answer the read after that, and says it writes two
/// from then on.
#[derive(Default)]
struct Unread {
    kv: FakeKv,
    /// How often it was asked how many keys it writes together.
    asked: AtomicUsize,
    /// How many reads it was asked since.
    reads: AtomicUsize,
}

impl Kv for Unread {
    async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
        if self.asked.load(Ordering::Relaxed) > 0 && self.reads.fetch_add(1, Ordering::Relaxed) == 0
        {
            return Err(StoreError::unavailable("the store is down"));
        }
        self.kv.get(key).await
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

    fn together(&self) -> usize {
        if self.asked.fetch_add(1, Ordering::Relaxed) == 0 {
            usize::MAX
        } else {
            2
        }
    }
}

#[test]
fn a_list_that_was_left_as_it_was_for_another_reason_was_not_refused() {
    let kv = Unread::default();
    let ran = finished(
        records::a_list_of_pairs_is_changed_whole_or_refused_before_anything_is_decided(&kv),
    );
    assert_eq!(
        ran.unwrap_err().to_string(),
        "a store that writes fewer keys together did not refuse a list, or changed it",
    );
}
