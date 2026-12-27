//! A key-value store in memory whose reads lag behind its writes.

use std::collections::BTreeMap;

use lunarlight_store::{Current, Kv, MemoryKv, Pair, Stamped, StoreError, Versionstamp};

use crate::held::Held;

/// A [`Kv`] in memory that answers old reads for a while, as a store kept in
/// several places does: after each write of a key, so many reads of it answer
/// what was there before. A write is held to what is there, as every `Kv`
/// holds one.
///
/// Those reads are the next ones, or, made [`by_turns`](Self::by_turns), every
/// second one, as where a call reaches now one place and now another: an old
/// answer comes after a new one, and a listing is old after a read that was not.
///
/// It is not [`Current`], so what asks for a store that is does not take it:
///
/// ```compile_fail,E0277
/// use lunarlight_store::{Current, Kv};
/// use lunarlight_testkit::LaggingKv;
///
/// fn signs_people_in<K: Kv + Current>(_: K) {}
///
/// signs_people_in(LaggingKv::new(1));
/// ```
///
/// [`FalselyCurrent`] says otherwise of it, for a test of why such a
/// component asks.
#[derive(Debug)]
pub struct LaggingKv {
    kv: MemoryKv,
    /// What the next reads of a key written lately answer.
    before: Held<BTreeMap<Vec<String>, Before>>,
    /// How many reads of a key after a write of it are not all of what is there.
    reads: usize,
    turns: bool,
}

/// What a key held before it was written.
struct Before {
    held: Option<Stamped>,
    /// How many more reads are not all of what is there.
    left: usize,
}

impl LaggingKv {
    /// An empty store, whose next `reads` reads of a key answer what it held
    /// before it was written.
    #[must_use]
    pub fn new(reads: usize) -> Self {
        Self {
            kv: MemoryKv::new(),
            before: Held::default(),
            reads,
            turns: false,
        }
    }

    /// An empty store that, after each write of a key, answers `reads` reads of
    /// it with what it held before, each after one that answers what is there.
    /// Until the last of them, a listing answers what was there before.
    #[must_use]
    pub fn by_turns(reads: usize) -> Self {
        Self {
            kv: MemoryKv::new(),
            before: Held::default(),
            reads: reads.saturating_mul(2),
            turns: true,
        }
    }

    /// Has the next reads of `key`, which was written, answer `held`, what it
    /// held. One written again meanwhile answers what it held at first.
    fn wrote(&self, key: &[String], held: Option<Stamped>) {
        let mut before = self.before.lock();
        let kept = before.entry(key.to_vec());
        kept.or_insert(Before { held, left: 0 }).left = self.reads;
        before.retain(|_, before| before.left > 0);
    }

    /// What a read of `key`, which holds `there`, answers: what was there
    /// before, or that by turns with what is there, which comes first.
    fn read(&self, key: &[String], there: Option<Stamped>) -> Option<Stamped> {
        let mut before = self.before.lock();
        let Some(late) = before.get_mut(key) else {
            return there;
        };
        let newest = self.turns && late.left.is_multiple_of(2);
        late.left = late.left.saturating_sub(1);
        let (held, spent) = (late.held.clone(), late.left == 0);
        if spent {
            before.remove(key);
        }
        if newest { there } else { held }
    }

    /// What a listing of `prefix`, which holds `pairs`, answers. It counts as a
    /// read of no key.
    fn listed(&self, prefix: &[String], mut pairs: Vec<Pair>) -> Vec<Pair> {
        let before = self.before.lock();
        pairs.retain(|pair| !before.contains_key(&pair.key));
        for (key, late) in before.iter() {
            if let Some(held) = &late.held
                && key.starts_with(prefix)
                && key.len() > prefix.len()
            {
                pairs.push(Pair {
                    key: key.clone(),
                    value: held.value.clone(),
                });
            }
        }
        pairs
    }
}

impl Kv for LaggingKv {
    async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
        let there = self.kv.get(key).await?;
        Ok(self.read(key, there))
    }

    async fn set_if(
        &self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> Result<Option<Versionstamp>, StoreError> {
        let held = self.kv.get(key).await?;
        let written = self.kv.set_if(key, value, expected).await?;
        if written.is_some() {
            self.wrote(key, held);
        }
        Ok(written)
    }

    async fn delete_if(&self, key: &[String], expected: Versionstamp) -> Result<bool, StoreError> {
        let held = self.kv.get(key).await?;
        let deleted = self.kv.delete_if(key, expected).await?;
        if deleted {
            self.wrote(key, held);
        }
        Ok(deleted)
    }

    async fn list(&self, prefix: &[String]) -> Result<Vec<Pair>, StoreError> {
        let pairs = self.kv.list(prefix).await?;
        Ok(self.listed(prefix, pairs))
    }
}

/// A [`LaggingKv`] that says it is [`Current`], which it is not: so a test
/// shows what a component that asks for a current store does over one that
/// lags.
#[derive(Debug)]
pub struct FalselyCurrent(pub LaggingKv);

impl Current for FalselyCurrent {}

impl Kv for FalselyCurrent {
    async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
        self.0.get(key).await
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
        self.0.list(prefix).await
    }
}

#[cfg(test)]
mod tests {
    use std::future::Future;

    use super::*;
    use crate::answered;

    fn done<T>(asked: impl Future<Output = Result<T, StoreError>>) -> T {
        answered(asked).unwrap().unwrap()
    }

    fn key(name: &str) -> Vec<String> {
        vec!["kept".to_owned(), name.to_owned()]
    }

    fn read(kv: &impl Kv, name: &str) -> Option<Vec<u8>> {
        done(kv.get(&key(name))).map(|stamped| stamped.value)
    }

    fn listed(kv: &impl Kv) -> Vec<Vec<u8>> {
        let pairs = done(kv.list(&["kept".to_owned()])).into_iter();
        pairs.map(|pair| pair.value).collect()
    }

    #[test]
    fn so_many_reads_after_a_write_answer_what_was_there_before() {
        let kv = FalselyCurrent(LaggingKv::new(2));
        let (one, two) = (b"1".to_vec(), b"2".to_vec());
        let first = done(kv.set_if(&key("a"), one.clone(), None)).unwrap();
        assert_eq!(listed(&kv), [] as [Vec<u8>; 0]);
        assert_eq!((read(&kv, "a"), read(&kv, "a")), (None, None));
        assert_eq!(read(&kv, "a"), Some(one.clone()));
        assert_eq!(listed(&kv), std::slice::from_ref(&one));
        let second = done(kv.set_if(&key("a"), two, Some(first))).unwrap();
        // A listing holds the keys under a prefix, and not the prefix itself.
        assert_eq!(done(kv.keys(&key("a"))), [] as [Vec<String>; 0]);
        // Written again before the reads were spent, it is as it was first.
        assert_eq!(read(&kv, "a"), Some(one.clone()));
        assert!(done(kv.delete_if(&key("a"), second)));
        assert_eq!(listed(&kv), std::slice::from_ref(&one));
        assert_eq!(read(&kv, "a"), Some(one.clone()));
        assert_eq!(read(&kv, "a"), Some(one));
        assert_eq!(read(&kv, "a"), None);
    }

    #[test]
    fn by_turns_an_old_answer_comes_after_a_new_one_and_a_listing_is_older_than_a_read() {
        let kv = LaggingKv::by_turns(2);
        let one = b"1".to_vec();
        assert!(done(kv.set_if(&key("a"), one.clone(), None)).is_some());
        for _ in 0..2 {
            assert_eq!(read(&kv, "a"), Some(one.clone()));
            assert_eq!(listed(&kv), [] as [Vec<u8>; 0]);
            assert_eq!(read(&kv, "a"), None);
        }
        assert_eq!(listed(&kv), std::slice::from_ref(&one));
        for _ in 0..2 {
            assert_eq!(read(&kv, "a"), Some(one.clone()));
        }
    }

    #[test]
    fn a_write_is_held_to_what_is_there_and_one_refused_ages_nothing() {
        let kv = LaggingKv::new(1);
        assert!(done(kv.set_if(&key("a"), b"1".to_vec(), None)).is_some());
        assert!(done(kv.set_if(&key("a"), b"2".to_vec(), None)).is_none());
        let unmet = Versionstamp("none".to_owned());
        assert!(!done(kv.delete_if(&key("a"), unmet)));
        assert_eq!(read(&kv, "a"), None);
        assert_eq!(read(&kv, "a"), Some(b"1".to_vec()));
    }

    #[test]
    fn a_store_that_lags_by_no_read_answers_what_is_there() {
        let kv = LaggingKv::new(0);
        assert!(done(kv.set_if(&key("a"), b"1".to_vec(), None)).is_some());
        assert_eq!(read(&kv, "a"), Some(b"1".to_vec()));
    }
}
