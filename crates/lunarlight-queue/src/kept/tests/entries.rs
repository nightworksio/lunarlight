//! The entries of a queue: the messages with none, those left behind, and how
//! much a claim asks of its store for them.

use super::*;

#[test]
fn a_message_whose_writer_stopped_before_its_entry_is_found_as_its_queue_is_looked_over() {
    let (kv, clock) = (FakeKv::default(), StoppedClock::default());
    let queue = queue(&kv, &clock, 2);
    sent(&queue, &["a", "b"]);
    // The sender of `a` stopped once it was written, and the consumer of `b`
    // once its claim was.
    removed(&kv, &queue.entry(&mail(), &due("a", 0, 0, 0)));
    let key = queue.key(HELD, &mail(), &id("b"));
    let held = now(kv.get(&key)).unwrap().unwrap();
    let mut row = Row::read(&held.value).unwrap();
    (row.state, row.attempts, row.claims) = (State::Waiting(60_000), 1, 1);
    let written = now(kv.set_if(&key, row.written(), Some(held.versionstamp)));
    assert!(written.unwrap().is_some());
    assert_eq!(claimed(&queue), Vec::<String>::new());
    assert_eq!(
        entries(&kv),
        [listed(&due("a", 0, 0, 0)), listed(&due("b", 60_000, 0, 1))]
    );
    assert_eq!(claimed(&queue), ["a"]);
    clock.advance(HELD_FOR);
    let again = now(queue.claim(&mail())).unwrap();
    assert_eq!(ids_and_tries(&again), [("a", 2), ("b", 2)]);
}

/// The id and the try of each delivery.
fn ids_and_tries(claimed: &[Delivery]) -> Vec<(&str, u32)> {
    let told = claimed.iter().map(|one| (one.id().as_str(), one.attempt()));
    told.collect()
}

#[test]
fn each_claim_looks_over_the_messages_after_those_the_last_one_looked_over() {
    let (kv, clock) = (FakeKv::default(), StoppedClock::default());
    let queue = queue(&kv, &clock, 1);
    let hour = Duration::from_hours(1);
    let late = ["a", "b", "c"].map(|one| {
        let outgoing = mail_queue().outgoing(id(one), &note(one)).unwrap();
        outgoing.after(hour)
    });
    now(queue.send(&mail(), late.to_vec())).unwrap();
    removed(&kv, &queue.entry(&mail(), &due("c", 3_600_000, 0, 0)));
    let place = "mail/lunarlight-queue/looked".to_owned();
    // One message is looked over by each claim, the place moved on past it,
    // and the place is let go of once the last was.
    for looked in [true, true, false] {
        assert_eq!(claimed(&queue), Vec::<String>::new());
        assert_eq!(keys(&kv).contains(&place), looked);
    }
    assert_eq!(entries(&kv).len(), 3);
    clock.advance(hour);
    for one in ["a", "b", "c"] {
        assert_eq!(claimed(&queue), [one]);
    }
}

/// A store that counts what it is asked, and the pages of the index among it.
struct Counting<'a> {
    kv: &'a FakeKv,
    asked: AtomicUsize,
    /// Where it answers each page of an index with no key, and a cursor, as a
    /// store that reads past what is no key of a listing may.
    empty: bool,
    pages: AtomicUsize,
}

impl<'a> Counting<'a> {
    fn new(kv: &'a FakeKv, empty: bool) -> Self {
        Self {
            kv,
            asked: AtomicUsize::new(0),
            empty,
            pages: AtomicUsize::new(0),
        }
    }

    fn asked(&self) {
        self.asked.fetch_add(1, Ordering::Relaxed);
    }
}

impl Current for Counting<'_> {}

impl Kv for Counting<'_> {
    async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
        self.asked();
        self.kv.get(key).await
    }

    async fn set_if(
        &self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> Result<Option<Versionstamp>, StoreError> {
        self.asked();
        self.kv.set_if(key, value, expected).await
    }

    async fn delete_if(&self, key: &[String], expected: Versionstamp) -> Result<bool, StoreError> {
        self.asked();
        self.kv.delete_if(key, expected).await
    }

    async fn list(&self, prefix: &[String]) -> Result<Vec<lunarlight_store::Pair>, StoreError> {
        self.asked();
        self.kv.list(prefix).await
    }

    async fn page(
        &self,
        prefix: &[String],
        after: Option<Cursor>,
        size: PageSize,
    ) -> Result<Page, StoreError> {
        self.asked();
        if !prefix.iter().any(|part| part == DUE) {
            return self.kv.page(prefix, after, size).await;
        }
        self.pages.fetch_add(1, Ordering::Relaxed);
        if !self.empty {
            return self.kv.page(prefix, after, size).await;
        }
        let mut past = prefix.to_vec();
        past.push("x".to_owned());
        let next = Cursor::after(prefix, &past)?;
        Ok(Page {
            keys: Vec::new(),
            next: Some(next),
        })
    }
}

#[test]
fn a_claim_asks_as_much_of_its_store_however_many_messages_wait_or_are_set_aside() {
    let asked = |held: usize| {
        let (kv, clock) = (FakeKv::default(), StoppedClock::default());
        let quick = queue(&kv, &clock, 2);
        let aside = row(State::Aside(0, Aside::new(AsideKind::Spent, "spent")));
        for n in 0..held {
            let one = format!("n{n:04}");
            sent(&quick, &[one.as_str()]);
            let set_aside = quick.key(HELD, &mail(), &id(&format!("a{n:04}")));
            put(&kv, &set_aside, &aside.written());
        }
        let counting = Counting::new(&kv, false);
        let queue = KvQueue::new(&counting, clock, HELD_FOR).unwrap().batch(2);
        assert_eq!(claimed(&queue).len(), 2);
        assert_eq!(counting.pages.load(Ordering::Relaxed), 1);
        counting.asked.load(Ordering::Relaxed)
    };
    // The entries and the two that are due; the place among the messages, a
    // page of them and the two looked over; the place among the marks and a
    // page of them; and the write of each claim, its entry made and its old
    // one read and let go of, and its mark looked for.
    let few = asked(4);
    assert_eq!(few, 3 + 5 + 2 + 2 * 5);
    assert_eq!(asked(400), few);
}

#[test]
fn a_claim_lets_go_of_no_more_than_twice_a_batch_of_entries_left_behind() {
    let (kv, clock) = (FakeKv::default(), StoppedClock::default());
    let queue = queue(&kv, &clock, 2);
    for n in 0..5 {
        let gone = due(&format!("gone{n}"), -1, 0, 0);
        put(&kv, &queue.entry(&mail(), &gone), MARK.as_bytes());
    }
    sent(&queue, &["a"]);
    assert_eq!(claimed(&queue), Vec::<String>::new());
    assert_eq!(entries(&kv).len(), 2);
    assert_eq!(claimed(&queue), ["a"]);
    assert_eq!(entries(&kv), [listed(&due("a", 60_000, 0, 1))]);
}

#[test]
fn a_store_that_answers_pages_with_no_key_is_asked_for_no_more_than_a_claim_looks_at() {
    let kv = FakeKv::default();
    let store = Counting::new(&kv, true);
    let queue = KvQueue::new(&store, StoppedClock::default(), HELD_FOR).unwrap();
    assert_eq!(claimed(&queue.batch(2)), Vec::<String>::new());
    assert_eq!(store.pages.load(Ordering::Relaxed), 4);
}

/// A store that lets every other caller take a turn before it answers, so that
/// consumers that ask at once each read before any of them writes.
struct Turns<'a>(&'a FakeKv);

impl Current for Turns<'_> {}

impl Kv for Turns<'_> {
    async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
        a_turn().await;
        self.0.get(key).await
    }

    async fn set_if(
        &self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> Result<Option<Versionstamp>, StoreError> {
        a_turn().await;
        self.0.set_if(key, value, expected).await
    }

    async fn delete_if(&self, key: &[String], expected: Versionstamp) -> Result<bool, StoreError> {
        a_turn().await;
        self.0.delete_if(key, expected).await
    }

    async fn list(&self, prefix: &[String]) -> Result<Vec<lunarlight_store::Pair>, StoreError> {
        a_turn().await;
        self.0.list(prefix).await
    }

    async fn page(
        &self,
        prefix: &[String],
        after: Option<Cursor>,
        size: PageSize,
    ) -> Result<Page, StoreError> {
        a_turn().await;
        self.0.page(prefix, after, size).await
    }
}

#[tokio::test]
async fn consumers_that_claim_at_once_hand_each_message_over_once_and_keep_one_entry_of_each() {
    let (kv, clock) = (FakeKv::default(), StoppedClock::default());
    let store = Turns(&kv);
    let queue = KvQueue::new(&store, clock, HELD_FOR).unwrap().batch(2);
    for one in ["a", "b", "c"] {
        mail_queue()
            .send(&queue, id(one), &note(one))
            .await
            .unwrap();
    }
    // Each finds `a` and `b` due, and of those that claim each at once, one
    // has it.
    let name = mail();
    let asked = (0..4).map(|_| queue.claim(&name));
    let mut handed = Vec::new();
    for claimed in together(asked).await {
        let ids = claimed
            .unwrap()
            .into_iter()
            .map(|one| one.id().as_str().to_owned());
        handed.extend(ids);
    }
    handed.sort();
    assert_eq!(handed, ["a", "b"]);
    let rest = queue.claim(&mail()).await.unwrap();
    assert_eq!(ids_and_tries(&rest), [("c", 1)]);
    let each = ["a", "b", "c"].map(|one| listed(&due(one, 60_000, 0, 1)));
    assert_eq!(entries(&kv), each);
    assert_eq!(queue.claim(&mail()).await.unwrap().len(), 0);
}
