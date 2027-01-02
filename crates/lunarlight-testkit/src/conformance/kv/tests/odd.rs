//! What a store may still do wrong once most of a case went well, each asked
//! of that case alone.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use lunarlight_store::{
    Kv, MOST_KEY_BYTES, Pair, Stamped, StoreError, Together, Versionstamp, Write, key_bytes,
    key_held, value_held,
};

use super::super::{batches, bounds, records};
use super::SMALL;
use crate::FakeKv;
use crate::testing::finished;

/// How an [`Oddity`] is odd.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Odd {
    /// It reads nothing at the longest key it keeps.
    LosesTheLongest,
    /// It says in words of its own that it does not write a key.
    NamesOtherwise,
    /// It reads the largest value it keeps a byte short.
    CutsTheLargest,
    /// It refuses a value larger than it keeps, and keeps it.
    TakesTheLarger,
    /// It says which key of a batch moved, and writes the others.
    WritesPastACheck,
    /// It says it writes two keys together once it wrote more.
    SaysFewerAfter,
    /// It says so once it refused to write more.
    SaysFewerRefusing,
    /// It does not answer the second read.
    ReadsOnce,
}

/// A store in memory that is odd in one way.
struct Oddity {
    kv: FakeKv,
    odd: Odd,
    reads: AtomicUsize,
    /// Whether it was handed a batch, and has not said how many it takes since.
    batched: AtomicBool,
}

impl Oddity {
    fn is(&self, odd: Odd) -> bool {
        self.odd == odd
    }

    /// Whether it is odd about its values, which it then keeps small.
    fn is_small(&self) -> bool {
        self.is(Odd::CutsTheLargest) || self.is(Odd::TakesTheLarger)
    }
}

impl Kv for Oddity {
    async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
        let second = self.reads.fetch_add(1, Ordering::Relaxed) == 1;
        if self.is(Odd::ReadsOnce) && second {
            return Err(StoreError::unavailable("the store is down"));
        }
        let mut held = self.kv.get(key).await?;
        if let Some(held) = held.as_mut()
            && self.is(Odd::CutsTheLargest)
            && held.value.len() == SMALL
        {
            held.value.pop();
        }
        let lost = self.is(Odd::LosesTheLongest) && key_bytes(key) == MOST_KEY_BYTES;
        Ok(held.filter(|_| !lost))
    }

    async fn set_if(
        &self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> Result<Option<Versionstamp>, StoreError> {
        if let Err(larger) = value_held(&value, self.most_value()) {
            if expected.is_some() {
                self.kv.set_if(key, value, expected).await?;
            }
            return Err(larger);
        }
        self.keeps(key)?;
        self.kv.set_if(key, value, expected).await
    }

    async fn delete_if(&self, key: &[String], expected: Versionstamp) -> Result<bool, StoreError> {
        self.kv.delete_if(key, expected).await
    }

    async fn list(&self, prefix: &[String]) -> Result<Vec<Pair>, StoreError> {
        self.kv.list(prefix).await
    }

    fn keeps(&self, key: &[String]) -> Result<(), StoreError> {
        let held = key_held(key, self.most_key());
        if self.is(Odd::NamesOtherwise) {
            return held.map_err(|_| StoreError::refused("the key is too long"));
        }
        held
    }

    fn most_value(&self) -> usize {
        if self.is_small() { SMALL } else { usize::MAX }
    }

    fn together(&self) -> usize {
        let fewer = self.is(Odd::SaysFewerAfter) || self.is(Odd::SaysFewerRefusing);
        if fewer && self.batched.swap(false, Ordering::Relaxed) {
            2
        } else {
            usize::MAX
        }
    }

    async fn write_together(&self, writes: Vec<Write>) -> Result<Together, StoreError> {
        self.batched.store(true, Ordering::Relaxed);
        if self.is(Odd::SaysFewerRefusing) {
            return Err(StoreError::refused("no batch is written"));
        }
        let wrote = self.kv.write_together(writes.clone()).await?;
        if self.is(Odd::WritesPastACheck) && matches!(wrote, Together::Moved { .. }) {
            for write in writes {
                if let Write::Set {
                    key,
                    value,
                    expected,
                } = write
                {
                    self.kv.set_if(&key, value, expected).await?;
                }
            }
        }
        Ok(wrote)
    }
}

#[test]
fn what_goes_wrong_late_in_a_case_fails_it_with_why() {
    for (odd, why) in [
        (
            Odd::LosesTheLongest,
            "a key of the most bytes it keeps was not read back",
        ),
        (
            Odd::NamesOtherwise,
            "a key longer than it writes is refused in other words where it is asked of it",
        ),
        (
            Odd::CutsTheLargest,
            "a value of the most bytes it keeps was not read back whole",
        ),
        (
            Odd::TakesTheLarger,
            "a value it refused took the place of the one it held",
        ),
        (
            Odd::WritesPastACheck,
            "a batch that moved at a key it checked wrote another",
        ),
        (
            Odd::SaysFewerAfter,
            "a store that writes fewer keys together did not refuse three records",
        ),
        (
            Odd::SaysFewerRefusing,
            "what three records become was decided before the store refused them",
        ),
        (
            Odd::ReadsOnce,
            "a record was said to be left while a write of it may still land",
        ),
    ] {
        let kv = oddity(odd);
        let ran = match odd {
            Odd::LosesTheLongest | Odd::NamesOtherwise => {
                finished(bounds::a_key_of_the_most_bytes_is_kept_and_no_longer_one_written(&kv))
            }
            Odd::CutsTheLargest | Odd::TakesTheLarger => {
                finished(bounds::a_value_of_the_most_bytes_is_kept_and_a_larger_one_refused(&kv))
            }
            Odd::WritesPastACheck => {
                finished(batches::a_batch_is_held_to_the_keys_it_only_checks_and_leaves_them(&kv))
            }
            Odd::SaysFewerAfter | Odd::SaysFewerRefusing => finished(
                records::records_are_changed_together_or_refused_before_anything_is_decided(&kv),
            ),
            Odd::ReadsOnce => finished(
                records::a_record_left_after_a_write_went_unanswered_is_unsettled_as_it_may_land(
                    &kv,
                ),
            ),
        };
        assert_eq!(ran.unwrap_err().to_string(), why, "{odd:?}");
    }
}

#[test]
fn a_list_decided_on_by_a_store_that_then_writes_fewer_fails_its_case() {
    for odd in [Odd::SaysFewerAfter, Odd::SaysFewerRefusing] {
        let kv = oddity(odd);
        let ran = finished(
            records::a_list_of_pairs_is_changed_whole_or_refused_before_anything_is_decided(&kv),
        );
        assert_eq!(
            ran.unwrap_err().to_string(),
            "what a list becomes was decided before the store refused it",
            "{odd:?}"
        );
    }
}

fn oddity(odd: Odd) -> Oddity {
    Oddity {
        kv: FakeKv::default(),
        odd,
        reads: AtomicUsize::new(0),
        batched: AtomicBool::new(false),
    }
}
