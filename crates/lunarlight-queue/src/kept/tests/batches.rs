//! A store that makes several writes in one step: what is sent, claimed and
//! done is one write there, and no consumer that stops leaves a part of it.

use super::*;

/// A store that makes writes together, and no write by itself.
struct OnlyTogether<'a>(&'a FakeKv);

impl Current for OnlyTogether<'_> {}

impl Kv for OnlyTogether<'_> {
    async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
        self.0.get(key).await
    }

    fn set_if(
        &self,
        _: &[String],
        _: Vec<u8>,
        _: Option<Versionstamp>,
    ) -> impl Future<Output = Result<Option<Versionstamp>, StoreError>> + Send {
        std::future::ready(Err(StoreError::unavailable("no write by itself")))
    }

    fn delete_if(
        &self,
        _: &[String],
        _: Versionstamp,
    ) -> impl Future<Output = Result<bool, StoreError>> + Send {
        std::future::ready(Err(StoreError::unavailable("no write by itself")))
    }

    async fn list(&self, prefix: &[String]) -> Result<Vec<lunarlight_store::Pair>, StoreError> {
        self.0.list(prefix).await
    }

    fn together(&self) -> usize {
        self.0.together()
    }

    async fn write_together(&self, writes: Vec<Write>) -> Result<Together, StoreError> {
        self.0.write_together(writes).await
    }
}

#[test]
fn a_message_is_sent_claimed_and_tidied_away_each_in_one_write() {
    let (kv, clock) = (FakeKv::default(), StoppedClock::default());
    let plain = queue(&kv, &clock, 5);
    now(plain.listed(&mail())).unwrap();
    let only = KvQueue::new(OnlyTogether(&kv), clock.clone(), HELD_FOR).unwrap();
    sent(&only, &["a"]);
    assert_eq!(entries(&kv), [listed(&due("a", 0, 0, 0))]);
    assert_eq!(claimed(&only), ["a"]);
    // The entry it was due under is let go of by itself, and by a later
    // claim where that fails.
    let left = [listed(&due("a", 0, 0, 0)), listed(&due("a", 60_000, 0, 1))];
    assert_eq!(entries(&kv), left);
    stopped(&kv, &plain, "a");
    assert_eq!(claimed(&only), Vec::<String>::new());
    let held = now(kv.get(&plain.key(HELD, &mail(), &id("a")))).unwrap();
    assert!(held.is_none());
    assert_eq!(marks(&kv), 1);
}

#[test]
fn one_sent_again_once_it_was_done_or_while_it_waits_is_not_written() {
    let (kv, clock) = (FakeKv::default(), StoppedClock::default());
    let queue = queue(&kv, &clock, 5);
    sent(&queue, &["a", "b"]);
    done(&queue, &[]);
    sent(&queue, &["c"]);
    let before = keys(&kv);
    clock.advance(Duration::from_secs(1));
    sent(&queue, &["a", "b", "c"]);
    assert_eq!(keys(&kv), before);
}
