use std::sync::atomic::{AtomicU32, Ordering};

use lunarlight_rand::Undrawn;
use lunarlight_store::{Kv, Pair, Stamped, Versionstamp};
use lunarlight_testkit::{FakeClock, FakeKv};

use super::*;
use crate::consumer::{Consumer, Received};
use crate::sender::Queue;
use crate::testing::{Note, id, mail, now};
use crate::tries::{AsideKind, Tries};

fn prefix() -> Vec<String> {
    vec!["once".to_owned()]
}

fn delivery(text: &str, attempt: u32) -> Delivery {
    Delivery::new(id(text), r#"{"text":"hi","count":1}"#, attempt)
}

/// The queue `mail`, whose handler counts each note it is handed and
/// answers `answer`.
fn counting(handled: &'static AtomicU32, answer: Result<(), Failure>) -> Queues {
    let handler = move |_: Received<Note>| {
        handled.fetch_add(1, Ordering::SeqCst);
        let answer = answer.clone();
        async move { answer }
    };
    let queue = Queue::new(mail()).tries(Tries {
        attempts: 2,
        ..Tries::STANDARD
    });
    Queues::new()
        .with(Consumer::new(queue, handler, Undrawn))
        .unwrap()
}

#[test]
fn a_message_is_handled_once_however_often_it_is_delivered() {
    static HANDLED: AtomicU32 = AtomicU32::new(0);
    let queues = counting(&HANDLED, Ok(()));
    let once = Once::new(FakeKv::default(), FakeClock::default(), prefix());
    for attempt in 1..=3 {
        let verdict = now(once.deliver(&queues, &mail(), delivery("n-1", attempt)));
        assert_eq!(verdict, Ok(Verdict::Done));
    }
    assert_eq!(HANDLED.load(Ordering::SeqCst), 1);
    assert_eq!(now(once.done(&mail(), &id("n-1"))), Ok(true));
    assert_eq!(now(once.done(&mail(), &id("n-2"))), Ok(false));
    now(once.deliver(&queues, &mail(), delivery("n-2", 1))).unwrap();
    assert_eq!(HANDLED.load(Ordering::SeqCst), 2);
}

#[test]
fn a_message_that_failed_is_not_marked_and_is_handled_again() {
    static HANDLED: AtomicU32 = AtomicU32::new(0);
    let queues = counting(&HANDLED, Err(Failure::again("down")));
    let once = Once::new(FakeKv::default(), FakeClock::default(), prefix());
    let first = now(once.deliver(&queues, &mail(), delivery("n-1", 1))).unwrap();
    assert_eq!(first.name(), "again");
    assert_eq!(now(once.done(&mail(), &id("n-1"))), Ok(false));
    let last = now(once.deliver(&queues, &mail(), delivery("n-1", 2))).unwrap();
    assert_eq!(last.name(), "aside");
    assert_eq!(HANDLED.load(Ordering::SeqCst), 2);
    assert_eq!(now(once.done(&mail(), &id("n-1"))), Ok(false));
}

#[test]
fn a_store_that_cannot_say_is_a_failure_that_may_pass() {
    static HANDLED: AtomicU32 = AtomicU32::new(0);
    let queues = counting(&HANDLED, Ok(()));
    let kv = FakeKv::default();
    let once = Once::new(&kv, FakeClock::default(), prefix());
    kv.fail_next(StoreError::unavailable("no answer in 5s"));
    let verdict = now(once.deliver(&queues, &mail(), delivery("n-1", 1))).unwrap();
    assert_eq!(
        verdict,
        Verdict::Again {
            after: Duration::from_secs(30)
        }
    );
    kv.fail_next(StoreError::unavailable("no answer in 5s"));
    let last = now(once.deliver(&queues, &mail(), delivery("n-1", 2))).unwrap();
    let Verdict::Aside(aside) = last else {
        panic!("not set aside: {last:?}");
    };
    assert_eq!(aside.kind(), AsideKind::Spent);
    assert!(aside.reason().contains("whether it was done is not known"), "{aside}");
    assert_eq!(HANDLED.load(Ordering::SeqCst), 0);
}

/// A store that reads and refuses every write.
struct Unwritable(FakeKv);

impl Kv for Unwritable {
    async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
        self.0.get(key).await
    }

    async fn set_if(
        &self,
        _: &[String],
        _: Vec<u8>,
        _: Option<Versionstamp>,
    ) -> Result<Option<Versionstamp>, StoreError> {
        Err(StoreError::unavailable("the disk is full"))
    }

    async fn delete_if(&self, key: &[String], expected: Versionstamp) -> Result<bool, StoreError> {
        self.0.delete_if(key, expected).await
    }

    async fn list(&self, prefix: &[String]) -> Result<Vec<Pair>, StoreError> {
        self.0.list(prefix).await
    }
}

#[test]
fn work_done_is_done_where_its_mark_cannot_be_kept() {
    static HANDLED: AtomicU32 = AtomicU32::new(0);
    let queues = counting(&HANDLED, Ok(()));
    let once = Once::new(Unwritable(FakeKv::default()), FakeClock::default(), prefix());
    for attempt in 1..=2 {
        let verdict = now(once.deliver(&queues, &mail(), delivery("n-1", attempt)));
        assert_eq!(verdict, Ok(Verdict::Done));
    }
    assert_eq!(HANDLED.load(Ordering::SeqCst), 2);
    assert!(now(once.mark(&mail(), &id("n-1"))).is_err());
}

#[test]
fn a_mark_is_kept_once() {
    let once = Once::new(FakeKv::default(), FakeClock::default(), prefix());
    assert_eq!(now(once.mark(&mail(), &id("n-1"))), Ok(true));
    assert_eq!(now(once.mark(&mail(), &id("n-1"))), Ok(false));
    assert_eq!(now(once.done(&mail(), &id("n-1"))), Ok(true));
}

#[test]
fn a_queue_with_no_consumer_is_unconsumed() {
    static HANDLED: AtomicU32 = AtomicU32::new(0);
    let queues = counting(&HANDLED, Ok(()));
    let once = Once::new(FakeKv::default(), FakeClock::default(), prefix());
    let none = QueueName::new("none").unwrap();
    let unconsumed = now(once.deliver(&queues, &none, delivery("n-1", 1))).unwrap_err();
    assert_eq!(unconsumed.queue(), &none);
}

/// A day.
const DAY: Duration = Duration::from_secs(86_400);

#[test]
fn marks_of_days_older_than_a_while_are_let_go_of_a_day_at_a_time() {
    let kv = FakeKv::default();
    let clock = FakeClock::default();
    let once = Once::new(&kv, &clock, prefix());
    // Nothing is let go of where nothing was marked.
    assert_eq!(now(once.forget(&mail(), DAY)), Ok(0));
    clock.advance(DAY);
    now(once.mark(&mail(), &id("old"))).unwrap();
    let other = QueueName::new("pages").unwrap();
    now(once.mark(&other, &id("old"))).unwrap();
    clock.advance(DAY.saturating_mul(2));
    now(once.mark(&mail(), &id("new"))).unwrap();
    // Something else kept at a mark's key is not a mark.
    let foreign = vec!["once".to_owned(), "mail".to_owned(), "x".to_owned()];
    now(kv.set_if(&foreign, b"not a mark".to_vec(), None)).unwrap();
    clock.advance(DAY);
    // `old` was marked on day 1 and `new` on day 3; it is day 4, and day 1
    // ended more than a day ago.
    assert_eq!(now(once.forget(&mail(), DAY)), Ok(1));
    assert_eq!(now(once.done(&mail(), &id("old"))), Ok(false));
    assert_eq!(now(once.done(&mail(), &id("new"))), Ok(true));
    assert_eq!(now(once.done(&other, &id("old"))), Ok(true));
    assert!(now(kv.get(&foreign)).unwrap().is_some());
    // Day 1's listing is gone, and the next call goes on from day 2.
    let listed = vec![
        "once".to_owned(),
        "marks by day".to_owned(),
        "mail".to_owned(),
        "1".to_owned(),
    ];
    assert!(now(kv.list(&listed)).unwrap().is_empty());
    let first = now(kv.get(&listed[..3])).unwrap().unwrap();
    assert_eq!(first.value, b"2");
    assert_eq!(now(once.forget(&mail(), DAY)), Ok(0));
    clock.advance(DAY);
    assert_eq!(now(once.forget(&mail(), DAY)), Ok(1));
    assert_eq!(now(once.done(&mail(), &id("new"))), Ok(false));
}

#[test]
fn a_listing_whose_mark_was_never_written_is_let_go_of_with_its_day() {
    let kv = FakeKv::default();
    let clock = FakeClock::default();
    let once = Once::new(&kv, &clock, prefix());
    now(once.mark(&mail(), &id("kept"))).unwrap();
    let key = vec!["once".to_owned(), "mail".to_owned(), "kept".to_owned()];
    let stamped = now(kv.get(&key)).unwrap().unwrap();
    assert!(now(kv.delete_if(&key, stamped.versionstamp)).unwrap());
    clock.advance(DAY.saturating_mul(3));
    assert_eq!(now(once.forget(&mail(), DAY)), Ok(0));
    let day = vec![
        "once".to_owned(),
        "marks by day".to_owned(),
        "mail".to_owned(),
        "0".to_owned(),
    ];
    assert!(now(kv.list(&day)).unwrap().is_empty());
}

#[test]
fn a_value_at_a_mark_s_key_that_is_no_mark_says_nothing_was_done() {
    let kv = FakeKv::default();
    let once = Once::new(&kv, FakeClock::default(), prefix());
    let key = vec!["once".to_owned(), "mail".to_owned(), "n-1".to_owned()];
    now(kv.set_if(&key, b"not a mark".to_vec(), None)).unwrap();
    assert_eq!(now(once.done(&mail(), &id("n-1"))), Ok(false));
}

#[test]
fn a_mark_is_its_instant_and_nothing_else_is_one() {
    assert_eq!(instant(&written(1_700)), Some(1_700));
    assert_eq!(instant(&written(-5)), Some(-5));
    assert_eq!(instant(b"lunarlight-queue-done 1\nsoon"), None);
    assert_eq!(instant(b"lunarlight-queue-done 2\n5"), None);
    assert_eq!(instant(b"lunarlight-queue-done 15"), None);
    assert_eq!(instant(&[0xff, 0xfe]), None);
}

#[test]
fn nothing_of_the_store_is_shown() {
    let once = Once::new(FakeKv::default(), FakeClock::default(), vec!["tok-4f9a".to_owned()]);
    assert_eq!(format!("{once:?}"), "Once { .. }");
}
