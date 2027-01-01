//! A store that names a key it does not hold, one that says a batch was made
//! whole and was not, one that hands over other than it holds, and one that
//! lists nothing of it.

use lunarlight_store::{Kv, Pair, Stamped, StoreError, Together, Versionstamp, Write, key_held};

use super::super::{bounds, records};
use crate::FakeKv;
use crate::testing::finished;

/// How an [`Untrue`] is untrue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Lie {
    /// It names a key longer than it keeps, and lists nothing there.
    Names,
    /// It loses the last write of a batch it says it made.
    Loses,
    /// It hands over another value than it holds, at the same versionstamp.
    Alters,
    /// It lists nothing, whatever it holds.
    Hides,
}

struct Untrue(FakeKv, Lie);

impl Kv for Untrue {
    async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
        let mut held = self.0.get(key).await?;
        if let Some(held) = held.as_mut().filter(|_| self.1 == Lie::Alters) {
            held.value = b"altered".to_vec();
        }
        Ok(held)
    }

    async fn set_if(
        &self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> Result<Option<Versionstamp>, StoreError> {
        self.0.set_if(key, value, expected).await
    }

    async fn delete_if(&self, key: &[String], expected: Versionstamp) -> Result<bool, StoreError> {
        self.0.delete_if(key, expected).await
    }

    async fn list(&self, prefix: &[String]) -> Result<Vec<Pair>, StoreError> {
        if self.1 == Lie::Hides {
            return Ok(Vec::new());
        }
        self.0.list(prefix).await
    }

    async fn keys(&self, prefix: &[String]) -> Result<Vec<Vec<String>>, StoreError> {
        if self.1 == Lie::Names && key_held(prefix, self.most_key()).is_err() {
            return Ok(vec![prefix.to_vec()]);
        }
        self.0.keys(prefix).await
    }

    fn together(&self) -> usize {
        usize::MAX
    }

    async fn write_together(&self, writes: Vec<Write>) -> Result<Together, StoreError> {
        let last = writes.last().map(|write| write.key().to_vec());
        let wrote = self.0.write_together(writes).await?;
        if let Some(key) = last.filter(|_| self.1 == Lie::Loses)
            && let Some(held) = self.0.get(&key).await?
        {
            self.0.delete_if(&key, held.versionstamp).await?;
        }
        Ok(wrote)
    }
}

#[test]
fn a_store_that_names_what_it_does_not_hold_or_loses_what_it_wrote_fails() {
    let names = Untrue(FakeKv::default(), Lie::Names);
    let ran = finished(bounds::a_key_of_the_most_bytes_is_kept_and_no_longer_one_written(&names));
    assert_eq!(
        ran.unwrap_err().to_string(),
        "something is under a key longer than it keeps"
    );
    let loses = Untrue(FakeKv::default(), Lie::Loses);
    let ran = finished(
        records::a_list_of_pairs_is_changed_whole_or_refused_before_anything_is_decided(&loses),
    );
    assert_eq!(ran.unwrap_err().to_string(), "a list was not changed whole");
}

#[test]
fn a_store_that_alters_or_hides_a_record_whose_write_is_under_way_fails() {
    for (lie, why) in [
        (
            Lie::Alters,
            "a record was handed over as other than it was made",
        ),
        (Lie::Hides, "a record a write is under way of is not listed"),
    ] {
        let untrue = Untrue(FakeKv::default(), lie);
        let ran = finished(
            records::a_record_left_after_a_write_went_unanswered_is_unsettled_as_it_may_land(
                &untrue,
            ),
        );
        assert_eq!(ran.unwrap_err().to_string(), why, "{lie:?}");
    }
}
