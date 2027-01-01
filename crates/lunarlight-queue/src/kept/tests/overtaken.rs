//! A consumer another overtakes, which writes what this one read first.

use super::*;

/// A store in which another consumer writes a key that has the part `part`
/// first, once.
struct Overtaken<'a> {
    kv: &'a FakeKv,
    part: &'static str,
    was: std::sync::atomic::AtomicBool,
}

impl Current for Overtaken<'_> {}

impl Kv for Overtaken<'_> {
    async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
        self.kv.get(key).await
    }

    async fn set_if(
        &self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> Result<Option<Versionstamp>, StoreError> {
        let written = self.kv.set_if(key, value, expected).await?;
        let is_told = key.iter().any(|part| part == self.part);
        let first = is_told && !self.was.swap(true, std::sync::atomic::Ordering::Relaxed);
        Ok(written.filter(|_| !first))
    }

    async fn delete_if(&self, key: &[String], expected: Versionstamp) -> Result<bool, StoreError> {
        self.kv.delete_if(key, expected).await
    }

    async fn list(&self, prefix: &[String]) -> Result<Vec<lunarlight_store::Pair>, StoreError> {
        self.kv.list(prefix).await
    }
}

#[test]
fn a_consumer_that_was_overtaken_looks_at_the_marks_after_those() {
    let (kv, clock) = aged();
    let was = std::sync::atomic::AtomicBool::new(false);
    let store = Overtaken {
        kv: &kv,
        part: PLACE,
        was,
    };
    let queue = KvQueue::new(store, clock, HELD_FOR).unwrap();
    done(&queue.batch(2).remembering(HELD_FOR), &["x"]);
    let left = ["a", "b", "c", "d", "x"].map(|id| format!("mail/lunarlight-queue/done/{id}"));
    assert_eq!(keys(&kv), left);
}

#[test]
fn a_verdict_is_not_written_where_another_consumer_wrote_the_message_first() {
    let (kv, clock) = (FakeKv::default(), StoppedClock::default());
    let store = Overtaken {
        kv: &kv,
        part: HELD,
        was: std::sync::atomic::AtomicBool::new(true),
    };
    let queue = KvQueue::new(store, clock, HELD_FOR).unwrap();
    sent(&queue, &["a"]);
    let claim = now(queue.claim(&mail())).unwrap().remove(0).claim();
    let overtaken = std::sync::atomic::Ordering::Relaxed;
    queue.kv.was.store(false, overtaken);
    let settled = now(queue.settle(&mail(), &claim, &Verdict::Done));
    assert_eq!(settled, Ok(false));
    assert_eq!(marks(&kv), 0);
}

#[test]
fn one_set_aside_is_not_revived_where_another_wrote_it_first() {
    let (kv, clock) = (FakeKv::default(), StoppedClock::default());
    let store = Overtaken {
        kv: &kv,
        part: HELD,
        was: std::sync::atomic::AtomicBool::new(true),
    };
    let queue = KvQueue::new(store, clock, HELD_FOR).unwrap();
    sent(&queue, &["a"]);
    let claim = now(queue.claim(&mail())).unwrap().remove(0).claim();
    let aside = Verdict::Aside(Aside::new(AsideKind::Refused, "no"));
    assert_eq!(now(queue.settle(&mail(), &claim, &aside)), Ok(true));
    let before = entries(&kv);
    let overtaken = std::sync::atomic::Ordering::Relaxed;
    queue.kv.was.store(false, overtaken);
    assert_eq!(now(queue.revive(&mail(), &id("a"))), Ok(false));
    assert_eq!(entries(&kv), before, "the other's entry is its own to make");
}

#[test]
fn a_verdict_is_written_where_the_message_s_entry_is_gone_already() {
    let (kv, clock) = (FakeKv::default(), StoppedClock::default());
    let queue = queue(&kv, &clock, 5);
    sent(&queue, &["a"]);
    let claim = now(queue.claim(&mail())).unwrap().remove(0).claim();
    removed(&kv, &queue.entry(&mail(), &due("a", 60_000, 0, 1)));
    let settled = now(queue.settle(&mail(), &claim, &Verdict::Done));
    assert_eq!(settled, Ok(true));
    assert_eq!(keys(&kv), ["mail/lunarlight-queue/done/a"]);
}
