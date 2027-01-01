//! A key-value store whose calls a test meddles with.

use std::fmt;
use std::sync::atomic::{AtomicUsize, Ordering};

use lunarlight_store::{Current, Kv, Pair, Stamped, StoreError, Versionstamp};

use crate::held::Held;

/// A call of a [`Kv`], as a [`MeddledKv`] tells its hooks of one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KvCall {
    /// A read of a key.
    Get,
    /// A write of a key.
    SetIf,
    /// A removal of a key.
    DeleteIf,
    /// A listing below a prefix.
    List,
}

impl KvCall {
    /// Whether it changes what the store holds: a write or a removal.
    #[must_use]
    pub const fn writes(self) -> bool {
        matches!(self, Self::SetIf | Self::DeleteIf)
    }
}

/// What happens before a call of the store `K`: the store beneath, the call and
/// its key, or the prefix of a listing. An error is the call's answer.
type Hook<'h, K> = Box<dyn Fn(&K, KvCall, &[String]) -> Result<(), StoreError> + Send + Sync + 'h>;

/// How often something still happens.
#[derive(Debug)]
struct Left(AtomicUsize);

impl Left {
    const fn of(times: usize) -> Self {
        Self(AtomicUsize::new(times))
    }

    /// Whether it happens once more, which is one time fewer left.
    fn spent(&self) -> bool {
        let fewer = |left: usize| left.checked_sub(1);
        self.0
            .try_update(Ordering::SeqCst, Ordering::SeqCst, fewer)
            .is_ok()
    }
}

/// Another writer, of the records with the part `part` in their key.
struct Crowd {
    part: String,
    left: Left,
}

/// A store over another, such as a [`FakeKv`](super::FakeKv) or a reference to
/// one, that fails where a test says, lets another writer in where a race is
/// lost, and keeps what it was asked.
///
/// It answers with what the store beneath does, and is asked with the four
/// calls every store writes out, so a store read by pages or written in
/// batches through it is asked with those, and each passes what the test put
/// in its way.
///
/// ```
/// use lunarlight_store::Kv as _;
/// use lunarlight_testkit::{FakeKv, MeddledKv, answered, key};
///
/// let held = FakeKv::default();
/// // The first write of a session is answered, and no other.
/// let kv = MeddledKv::over(&held).failing_writes("session", 1);
/// let (one, other) = (key(&["session", "one"]), key(&["session", "other"]));
/// assert!(answered(kv.set_if(&one, vec![1], None)).unwrap().is_ok());
/// assert!(answered(kv.set_if(&other, vec![1], None)).unwrap().is_err());
/// assert!(answered(held.get(&other)).unwrap().unwrap().is_none());
/// ```
pub struct MeddledKv<'h, K> {
    kv: K,
    before: Vec<Hook<'h, K>>,
    crowd: Option<Crowd>,
    calls: Held<Vec<(KvCall, Vec<String>)>>,
}

/// Neither a key nor a value is shown.
impl<K> fmt::Debug for MeddledKv<'_, K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("MeddledKv(..)")
    }
}

/// Whether `part` is one of the parts of `key`.
fn holds(key: &[String], part: &str) -> bool {
    key.iter().any(|one| one == part)
}

impl<'h, K: Kv> MeddledKv<'h, K> {
    /// A store over `kv` that nothing meddles with yet.
    #[must_use]
    pub fn over(kv: K) -> Self {
        Self {
            kv,
            before: Vec::new(),
            crowd: None,
            calls: Held::default(),
        }
    }

    /// The same, with `hook` run before each call, once it is waited for: with
    /// the store beneath, which it may read and write as somebody else would
    /// meanwhile, the call, and its key or its prefix. An error it answers is
    /// the call's, and the store beneath is not asked. Hooks run in the order
    /// they were given, up to the first that fails.
    #[must_use]
    pub fn before(
        mut self,
        hook: impl Fn(&K, KvCall, &[String]) -> Result<(), StoreError> + Send + Sync + 'h,
    ) -> Self {
        self.before.push(Box::new(hook));
        self
    }

    /// The same, which answers the first `pass` writes and removals of a key
    /// with the part `part`, and no more: each later one is refused as
    /// unavailable, with nothing written.
    #[must_use]
    pub fn failing_writes(self, part: &str, pass: usize) -> Self {
        let (part, left) = (part.to_owned(), Left::of(pass));
        self.before(move |_, call, key| {
            if call.writes() && holds(key, &part) && !left.spent() {
                return Err(StoreError::unavailable("down"));
            }
            Ok(())
        })
    }

    /// The same, beside which somebody else writes a record with the part
    /// `part` in its key again, as it is, after each of the first `times`
    /// reads that find one: the reader's own write of what it read is late.
    #[must_use]
    pub fn crowded(mut self, part: &str, times: usize) -> Self {
        self.crowd = Some(Crowd {
            part: part.to_owned(),
            left: Left::of(times),
        });
        self
    }

    /// Every call it was asked and that was waited for, whatever each
    /// answered, with its key or its prefix, in order.
    #[must_use]
    pub fn calls(&self) -> Vec<(KvCall, Vec<String>)> {
        self.calls.lock().clone()
    }

    /// The store beneath, once `call` of `key` is kept and every hook has let
    /// it through.
    fn asked(&self, call: KvCall, key: &[String]) -> Result<&K, StoreError> {
        self.calls.lock().push((call, key.to_vec()));
        for hook in &self.before {
            hook(&self.kv, call, key)?;
        }
        Ok(&self.kv)
    }
}

impl<K: Current> Current for MeddledKv<'_, K> {}

impl<K: Kv> Kv for MeddledKv<'_, K> {
    async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
        let kv = self.asked(KvCall::Get, key)?;
        let read = kv.get(key).await?;
        if let (Some(held), Some(crowd)) = (&read, &self.crowd)
            && holds(key, &crowd.part)
            && crowd.left.spent()
        {
            let stamp = Some(held.versionstamp.clone());
            kv.set_if(key, held.value.clone(), stamp).await?;
        }
        Ok(read)
    }

    async fn set_if(
        &self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> Result<Option<Versionstamp>, StoreError> {
        let kv = self.asked(KvCall::SetIf, key)?;
        kv.set_if(key, value, expected).await
    }

    async fn delete_if(&self, key: &[String], expected: Versionstamp) -> Result<bool, StoreError> {
        let kv = self.asked(KvCall::DeleteIf, key)?;
        kv.delete_if(key, expected).await
    }

    async fn list(&self, prefix: &[String]) -> Result<Vec<Pair>, StoreError> {
        self.asked(KvCall::List, prefix)?.list(prefix).await
    }

    fn one_wins(&self) -> bool {
        self.kv.one_wins()
    }

    fn most_key(&self) -> usize {
        self.kv.most_key()
    }

    fn most_value(&self) -> usize {
        self.kv.most_value()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::finished;
    use crate::{FakeKv, key};

    /// What `kv` answers a first write of `key`.
    fn made(kv: &impl Kv, key: &[String]) -> Result<Option<Versionstamp>, StoreError> {
        finished(kv.set_if(key, b"one".to_vec(), None))
    }

    #[test]
    fn a_store_nothing_meddles_with_answers_as_the_one_beneath_and_keeps_each_call() {
        let (held, session) = (FakeKv::default(), key(&["session", "one"]));
        let kv = MeddledKv::over(&held);
        let stamp = made(&kv, &session).unwrap().unwrap();
        let read = finished(kv.get(&session)).unwrap().unwrap();
        assert_eq!(read.value, b"one");
        assert_eq!(finished(held.get(&session)), Ok(Some(read)));
        let prefix = key(&["session"]);
        assert_eq!(finished(kv.list(&prefix)).unwrap().len(), 1);
        assert_eq!(finished(kv.delete_if(&session, stamp)), Ok(true));
        assert!(finished(held.get(&session)).unwrap().is_none());
        drop(kv.get(&session));
        assert_eq!(
            kv.calls(),
            [
                (KvCall::SetIf, session.clone()),
                (KvCall::Get, session.clone()),
                (KvCall::List, prefix),
                (KvCall::DeleteIf, session),
            ]
        );
    }

    #[test]
    fn writes_of_a_kind_fail_past_those_that_pass_and_nothing_else_does() {
        let held = FakeKv::default();
        let kv = MeddledKv::over(&held).failing_writes("session", 2);
        let down = StoreError::unavailable("down");
        let (one, other) = (key(&["session", "one"]), key(&["session", "other"]));
        let stamp = made(&kv, &one).unwrap().unwrap();
        assert!(finished(kv.get(&one)).unwrap().is_some());
        assert_eq!(finished(kv.delete_if(&one, stamp)), Ok(true));
        assert_eq!(made(&kv, &other), Err(down.clone()));
        let none = Versionstamp("none".to_owned());
        assert_eq!(finished(kv.delete_if(&other, none)), Err(down));
        assert!(finished(kv.get(&other)).unwrap().is_none());
        assert!(finished(kv.list(&key(&["session"]))).unwrap().is_empty());
        assert!(made(&kv, &key(&["limit", "one"])).unwrap().is_some());
        assert_eq!(kv.calls().len(), 8);
    }

    #[test]
    fn a_hook_meddles_with_the_store_beneath_and_its_error_is_the_call_s() {
        let (held, session) = (FakeKv::default(), key(&["session", "one"]));
        let refused = StoreError::refused("no listing");
        let kv = MeddledKv::over(&held)
            .before(|kv, call, key| {
                if call == KvCall::SetIf {
                    made(kv, key)?;
                }
                Ok(())
            })
            .before(|_, call, _| match call {
                KvCall::List => Err(StoreError::refused("no listing")),
                _ => Ok(()),
            })
            .before(|_, call, _| {
                assert_ne!(call, KvCall::List, "a hook after one that failed");
                Ok(())
            });
        // Somebody else made the key first.
        assert_eq!(made(&kv, &session), Ok(None));
        assert!(finished(held.get(&session)).unwrap().is_some());
        assert_eq!(finished(kv.list(&session)), Err(refused));
    }

    #[test]
    fn a_crowded_record_is_written_again_after_so_many_reads_that_find_it() {
        let held = FakeKv::default();
        let kv = MeddledKv::over(&held).crowded("session", 2);
        let (session, limit) = (key(&["session", "one"]), key(&["limit", "one"]));
        // A read that finds nothing is none of them.
        assert!(finished(kv.get(&session)).unwrap().is_none());
        for key in [&session, &limit] {
            made(&held, key).unwrap();
        }
        let late = |key: &[String]| {
            let read = finished(kv.get(key)).unwrap().unwrap();
            assert_eq!(read.value, b"one");
            let wrote = finished(kv.set_if(key, read.value, Some(read.versionstamp)));
            wrote.unwrap().is_none()
        };
        assert!(!late(&limit));
        assert!(late(&session));
        assert!(late(&session));
        assert!(!late(&session));
    }

    #[test]
    fn it_holds_what_the_store_beneath_does_and_wins_as_it_does() {
        for held in [FakeKv::default(), FakeKv::unproven()] {
            let kv = MeddledKv::over(&held);
            assert_eq!(kv.one_wins(), held.one_wins());
            assert_eq!(kv.most_key(), held.most_key());
            assert_eq!(kv.most_value(), held.most_value());
        }
    }

    #[test]
    fn a_call_that_writes_is_told_from_one_that_reads() {
        let writing = [KvCall::SetIf, KvCall::DeleteIf];
        assert!(writing.into_iter().all(KvCall::writes));
        assert!(![KvCall::Get, KvCall::List].into_iter().any(KvCall::writes));
    }

    #[test]
    fn no_key_it_was_asked_is_shown() {
        let held = FakeKv::default();
        let kv = MeddledKv::over(&held);
        made(&kv, &key(&["tok-4f9a"])).unwrap();
        assert_eq!(format!("{kv:?}"), "MeddledKv(..)");
    }
}
