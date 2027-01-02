use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use lunarlight_rand::Undrawn;
use lunarlight_store::{Current, Kv, Pair, Stamped, Versionstamp};
use lunarlight_testkit::{FakeKv, FalselyCurrent, LaggingKv, StoppedClock};

use super::*;
use crate::Tries;
use crate::consumer::{Consumer, Received};
use crate::testing::{Note, event, id, mail, mail_queue, now};
use crate::tries::{AsideKind, STANDARD_TRIES};

fn prefix() -> Vec<String> {
    vec!["once".to_owned()]
}

fn delivery(text: &str, attempt: u32) -> Delivery {
    Delivery::new(id(text), event(text, r#"{"text":"hi","count":1}"#), attempt)
}

/// The queue `mail`, whose handler counts each note it is handed and
/// answers `answer`.
fn counting(handled: &'static AtomicU32, answer: Result<(), WorkError>) -> Queues {
    let handle = move |_: Received<Note>| {
        handled.fetch_add(1, Ordering::SeqCst);
        let answer = answer.clone();
        async move { answer }
    };
    let queue = mail_queue().tries(Tries {
        attempts: 2,
        ..STANDARD_TRIES
    });
    Queues::new()
        .with(Consumer::new(queue, handle, Undrawn))
        .unwrap()
}

#[test]
fn a_message_is_handled_once_however_often_it_is_delivered() {
    static HANDLED: AtomicU32 = AtomicU32::new(0);
    let queues = counting(&HANDLED, Ok(()));
    let once = Once::new(FakeKv::default(), StoppedClock::default(), prefix());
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

/// Why a store is asked for that is `Current`.
#[test]
fn over_a_store_that_lags_a_message_that_was_done_is_handled_again() {
    static HANDLED: AtomicU32 = AtomicU32::new(0);
    let queues = counting(&HANDLED, Ok(()));
    let kv = FalselyCurrent(LaggingKv::new(1));
    let once = Once::new(kv, StoppedClock::default(), prefix());
    for (attempt, handled) in [(1, 1), (2, 2), (3, 2)] {
        let verdict = now(once.deliver(&queues, &mail(), delivery("n-1", attempt)));
        assert_eq!(verdict, Ok(Verdict::Done));
        assert_eq!(HANDLED.load(Ordering::SeqCst), handled, "try {attempt}");
    }
}

#[test]
fn a_message_that_failed_is_not_marked_and_is_handled_again() {
    static HANDLED: AtomicU32 = AtomicU32::new(0);
    let queues = counting(&HANDLED, Err(WorkError::again("down")));
    let once = Once::new(FakeKv::default(), StoppedClock::default(), prefix());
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
    let once = Once::new(&kv, StoppedClock::default(), prefix());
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
    assert!(
        aside.reason().contains("whether it was done is not known"),
        "{aside}"
    );
    assert_eq!(HANDLED.load(Ordering::SeqCst), 0);
}

/// A store that reads and refuses every write.
struct Unwritable(FakeKv);

impl Current for Unwritable {}

impl Kv for Unwritable {
    async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
        self.0.get(key).await
    }

    fn set_if(
        &self,
        _: &[String],
        _: Vec<u8>,
        _: Option<Versionstamp>,
    ) -> impl Future<Output = Result<Option<Versionstamp>, StoreError>> + Send {
        std::future::ready(Err(StoreError::unavailable("the disk is full")))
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
    let once = Once::new(
        Unwritable(FakeKv::default()),
        StoppedClock::default(),
        prefix(),
    );
    for attempt in 1..=2 {
        let verdict = now(once.deliver(&queues, &mail(), delivery("n-1", attempt)));
        assert_eq!(verdict, Ok(Verdict::Done));
    }
    assert_eq!(HANDLED.load(Ordering::SeqCst), 2);
    assert!(now(once.mark(&mail(), &id("n-1"))).is_err());
}

#[test]
fn a_mark_is_kept_once() {
    let once = Once::new(FakeKv::default(), StoppedClock::default(), prefix());
    assert_eq!(now(once.mark(&mail(), &id("n-1"))), Ok(true));
    assert_eq!(now(once.mark(&mail(), &id("n-1"))), Ok(false));
    assert_eq!(now(once.done(&mail(), &id("n-1"))), Ok(true));
}

#[test]
fn a_queue_with_no_consumer_is_unconsumed() {
    static HANDLED: AtomicU32 = AtomicU32::new(0);
    let queues = counting(&HANDLED, Ok(()));
    let once = Once::new(FakeKv::default(), StoppedClock::default(), prefix());
    let none = QueueName::new("none").unwrap();
    let unconsumed = now(once.deliver(&queues, &none, delivery("n-1", 1))).unwrap_err();
    assert_eq!(unconsumed.queue(), &none);
}

/// A day.
const DAY: Duration = Duration::from_hours(24);

/// A `forget` that let go of `marks` marks, and left no day to walk.
fn gone(marks: usize) -> Forgotten {
    Forgotten { marks, more: false }
}

#[test]
fn a_mark_of_long_ago_has_one_call_walk_no_more_than_its_most_days() {
    // It is the day after the last walked, and a day is kept: the days walked
    // are those of `days`, and a call more where one is left.
    for (days, more) in [(MOST_DAYS, false), (MOST_DAYS + 1, true)] {
        let (kv, clock) = (FakeKv::default(), StoppedClock::default());
        let once = Once::new(&kv, &clock, prefix());
        now(once.mark(&mail(), &id("old"))).unwrap();
        clock.advance(DAY.saturating_mul(days - 1));
        now(once.mark(&mail(), &id("new"))).unwrap();
        clock.advance(DAY.saturating_mul(2));
        let first = now(once.forget(&mail(), DAY)).unwrap();
        let marks = if more { 1 } else { 2 };
        assert_eq!(first, Forgotten { marks, more }, "{days}");
        assert_eq!(
            now(once.forget(&mail(), DAY)),
            Ok(gone(2 - marks)),
            "{days}"
        );
        assert_eq!(now(once.done(&mail(), &id("new"))), Ok(false));
    }
}

#[test]
fn marks_of_days_older_than_a_while_are_let_go_of_a_day_at_a_time() {
    let kv = FakeKv::default();
    let clock = StoppedClock::default();
    let once = Once::new(&kv, &clock, prefix());
    // Nothing is let go of where nothing was marked.
    assert_eq!(now(once.forget(&mail(), DAY)), Ok(gone(0)));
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
    assert_eq!(now(once.forget(&mail(), DAY)), Ok(gone(1)));
    assert_eq!(now(once.done(&mail(), &id("old"))), Ok(false));
    assert_eq!(now(once.done(&mail(), &id("new"))), Ok(true));
    assert_eq!(now(once.done(&other, &id("old"))), Ok(true));
    assert!(now(kv.get(&foreign)).unwrap().is_some());
    // Day 1's listing is gone, and the next call goes on from day 3.
    let listed = vec![
        "once".to_owned(),
        "marks by day".to_owned(),
        "mail".to_owned(),
        "1".to_owned(),
    ];
    assert_eq!(now(kv.list(&listed)).unwrap(), Vec::<Pair>::new());
    let first = now(kv.get(&listed[..3])).unwrap().unwrap();
    assert_eq!(first.value, b"3");
    assert_eq!(now(once.forget(&mail(), DAY)), Ok(gone(0)));
    clock.advance(DAY);
    assert_eq!(now(once.forget(&mail(), DAY)), Ok(gone(1)));
    assert_eq!(now(once.done(&mail(), &id("new"))), Ok(false));
}

#[test]
fn a_listing_whose_mark_was_never_written_is_let_go_of_with_its_day() {
    let kv = FakeKv::default();
    let clock = StoppedClock::default();
    let once = Once::new(&kv, &clock, prefix());
    now(once.mark(&mail(), &id("kept"))).unwrap();
    let key = vec!["once".to_owned(), "mail".to_owned(), "kept".to_owned()];
    let stamped = now(kv.get(&key)).unwrap().unwrap();
    assert!(now(kv.delete_if(&key, stamped.versionstamp)).unwrap());
    clock.advance(DAY.saturating_mul(3));
    assert_eq!(now(once.forget(&mail(), DAY)), Ok(gone(0)));
    let day = vec![
        "once".to_owned(),
        "marks by day".to_owned(),
        "mail".to_owned(),
        "0".to_owned(),
    ];
    assert_eq!(now(kv.list(&day)).unwrap(), Vec::<Pair>::new());
}

#[test]
fn a_mark_written_again_at_the_last_instant_kept_outlives_its_old_listing() {
    let kv = FakeKv::default();
    let clock = StoppedClock::default();
    let once = Once::new(&kv, &clock, prefix());
    clock.advance(DAY);
    now(once.mark(&mail(), &id("again"))).unwrap();
    let key = vec!["once".to_owned(), "mail".to_owned(), "again".to_owned()];
    let stamped = now(kv.get(&key)).unwrap().unwrap();
    assert!(now(kv.delete_if(&key, stamped.versionstamp)).unwrap());
    // Marked again two days on, it is listed under day 1 still, and under
    // day 3.
    clock.advance(DAY.saturating_mul(2));
    now(once.mark(&mail(), &id("again"))).unwrap();
    // A day later, the mark is exactly as old as what is let go of: it is
    // kept, though day 1 is walked.
    clock.advance(DAY);
    assert_eq!(now(once.forget(&mail(), DAY)), Ok(gone(0)));
    assert_eq!(now(once.done(&mail(), &id("again"))), Ok(true));
}

/// The key of the first day of `mail`'s marks not yet let go of.
fn first_of_mail() -> Vec<String> {
    vec![
        "once".to_owned(),
        "marks by day".to_owned(),
        "mail".to_owned(),
    ]
}

#[test]
fn a_mark_dated_by_a_clock_that_is_behind_is_let_go_of_too() {
    let kv = FakeKv::default();
    let (ahead, behind) = (StoppedClock::default(), StoppedClock::default());
    ahead.advance(DAY.saturating_mul(5));
    behind.advance(DAY);
    let on_time = Once::new(&kv, &ahead, prefix());
    let late = Once::new(&kv, &behind, prefix());
    now(on_time.mark(&mail(), &id("ahead"))).unwrap();
    now(late.mark(&mail(), &id("behind"))).unwrap();
    // `behind` is listed under day 1, before the first day the marks
    // began on, so that day moves back to it.
    let first = now(kv.get(&first_of_mail())).unwrap().unwrap();
    assert_eq!(first.value, b"1");
    // It is day 7, and days 1 to 5 ended more than a day ago.
    ahead.advance(DAY.saturating_mul(2));
    assert_eq!(now(on_time.forget(&mail(), DAY)), Ok(gone(2)));
    assert_eq!(now(on_time.done(&mail(), &id("behind"))), Ok(false));
    assert_eq!(now(on_time.done(&mail(), &id("ahead"))), Ok(false));
    let first = now(kv.get(&first_of_mail())).unwrap().unwrap();
    assert_eq!(first.value, b"6");
}

#[test]
fn a_first_day_that_is_no_day_is_set_by_the_next_mark() {
    let kv = FakeKv::default();
    let clock = StoppedClock::default();
    let once = Once::new(&kv, &clock, prefix());
    now(kv.set_if(&first_of_mail(), b"soon".to_vec(), None)).unwrap();
    clock.advance(DAY.saturating_mul(3));
    assert_eq!(now(once.forget(&mail(), DAY)), Ok(gone(0)));
    clock.advance(DAY);
    now(once.mark(&mail(), &id("n-1"))).unwrap();
    let first = now(kv.get(&first_of_mail())).unwrap().unwrap();
    assert_eq!(first.value, b"4");
    clock.advance(DAY.saturating_mul(2));
    assert_eq!(now(once.forget(&mail(), DAY)), Ok(gone(1)));
}

#[test]
fn a_key_below_a_day_s_listing_that_is_no_listing_is_left() {
    let kv = FakeKv::default();
    let clock = StoppedClock::default();
    let once = Once::new(&kv, &clock, prefix());
    now(once.mark(&mail(), &id("n-1"))).unwrap();
    let mut below = first_of_mail();
    below.extend(["0".to_owned(), "n-1".to_owned(), "more".to_owned()]);
    now(kv.set_if(&below, Vec::new(), None)).unwrap();
    clock.advance(DAY.saturating_mul(3));
    assert_eq!(now(once.forget(&mail(), DAY)), Ok(gone(1)));
    assert!(now(kv.get(&below)).unwrap().is_some());
}

/// A store whose first write of the first day of `mail`'s marks, once
/// `armed`, follows that of another mark's day, `moved`: two marks that
/// set the day at once.
struct MovedMeanwhile {
    kv: FakeKv,
    moved: &'static [u8],
    armed: AtomicBool,
}

impl Current for MovedMeanwhile {}

impl Kv for MovedMeanwhile {
    async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
        self.kv.get(key).await
    }

    async fn set_if(
        &self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> Result<Option<Versionstamp>, StoreError> {
        if key == first_of_mail() && self.armed.swap(false, Ordering::SeqCst) {
            let kept = self.kv.get(key).await?.map(|kept| kept.versionstamp);
            self.kv.set_if(key, self.moved.to_vec(), kept).await?;
        }
        self.kv.set_if(key, value, expected).await
    }

    async fn delete_if(&self, key: &[String], expected: Versionstamp) -> Result<bool, StoreError> {
        self.kv.delete_if(key, expected).await
    }

    async fn list(&self, under: &[String]) -> Result<Vec<Pair>, StoreError> {
        self.kv.list(under).await
    }
}

#[test]
fn a_first_day_moved_by_another_mark_meanwhile_is_read_again() {
    // Moved later, it is moved back to this mark's day; moved earlier, it
    // is left where it is.
    for (moved, first) in [(&b"5"[..], &b"2"[..]), (&b"1"[..], &b"1"[..])] {
        let kv = MovedMeanwhile {
            kv: FakeKv::default(),
            moved,
            armed: AtomicBool::new(true),
        };
        let clock = StoppedClock::default();
        clock.advance(DAY.saturating_mul(2));
        let once = Once::new(&kv, &clock, prefix());
        assert_eq!(now(once.mark(&mail(), &id("n-1"))), Ok(true));
        let kept = now(kv.get(&first_of_mail())).unwrap().unwrap();
        assert_eq!(kept.value, first);
    }
}

/// A store whose first listing, once `armed`, is followed before it is
/// answered by a whole `forget` that `clock` dates: two that walk a day at
/// once.
struct ForgetRaced {
    kv: FakeKv,
    clock: StoppedClock,
    armed: AtomicBool,
}

impl Current for ForgetRaced {}

impl Kv for ForgetRaced {
    async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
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

    async fn list(&self, under: &[String]) -> Result<Vec<Pair>, StoreError> {
        let listed = self.kv.list(under).await?;
        if self.armed.swap(false, Ordering::SeqCst) {
            let once = Once::new(&self.kv, &self.clock, prefix());
            assert_eq!(once.forget(&mail(), DAY).await, Ok(gone(1)));
        }
        Ok(listed)
    }
}

#[test]
fn of_two_that_walk_a_day_at_once_one_lets_go_of_each_mark() {
    let clock = StoppedClock::default();
    let kv = ForgetRaced {
        kv: FakeKv::default(),
        clock: clock.clone(),
        armed: AtomicBool::new(false),
    };
    let once = Once::new(&kv, &clock, prefix());
    now(once.mark(&mail(), &id("n-1"))).unwrap();
    clock.advance(DAY.saturating_mul(3));
    kv.armed.store(true, Ordering::SeqCst);
    assert_eq!(now(once.forget(&mail(), DAY)), Ok(gone(0)));
    assert_eq!(now(once.done(&mail(), &id("n-1"))), Ok(false));
}

/// A store whose first listing, once `armed`, is followed before it is
/// answered by a mark of `meanwhile` that `clock` dates: a mark written
/// while a `forget` walks its day.
struct MarkedMeanwhile {
    kv: FakeKv,
    clock: StoppedClock,
    armed: AtomicBool,
}

impl Current for MarkedMeanwhile {}

impl Kv for MarkedMeanwhile {
    async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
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

    async fn list(&self, under: &[String]) -> Result<Vec<Pair>, StoreError> {
        let listed = self.kv.list(under).await?;
        if self.armed.swap(false, Ordering::SeqCst) {
            let once = Once::new(&self.kv, &self.clock, prefix());
            once.mark(&mail(), &id("meanwhile")).await?;
        }
        Ok(listed)
    }
}

#[test]
fn a_day_a_mark_is_listed_under_while_it_is_walked_is_walked_again() {
    let kv = MarkedMeanwhile {
        kv: FakeKv::default(),
        clock: StoppedClock::default(),
        armed: AtomicBool::new(false),
    };
    let clock = StoppedClock::default();
    let once = Once::new(&kv, &clock, prefix());
    now(once.mark(&mail(), &id("first"))).unwrap();
    clock.advance(DAY.saturating_mul(3));
    kv.armed.store(true, Ordering::SeqCst);
    // Day 0 is listed before `meanwhile` is, and walked again after.
    assert_eq!(now(once.forget(&mail(), DAY)), Ok(gone(2)));
    assert_eq!(now(once.done(&mail(), &id("first"))), Ok(false));
    assert_eq!(now(once.done(&mail(), &id("meanwhile"))), Ok(false));
    let first = now(kv.get(&first_of_mail())).unwrap().unwrap();
    assert_eq!(first.value, b"2");
}

/// A store whose first write of a mark of `mail`, once `armed`, waits for
/// a `forget` that `clock` dates: a day walked between a mark's listing
/// and the mark.
struct ForgottenMeanwhile {
    kv: FakeKv,
    clock: StoppedClock,
    armed: AtomicBool,
}

impl Current for ForgottenMeanwhile {}

impl Kv for ForgottenMeanwhile {
    async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
        self.kv.get(key).await
    }

    async fn set_if(
        &self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> Result<Option<Versionstamp>, StoreError> {
        let a_mark = key.get(1).is_some_and(|queue| queue == "mail");
        if a_mark && self.armed.swap(false, Ordering::SeqCst) {
            let once = Once::new(&self.kv, &self.clock, prefix());
            once.forget(&mail(), DAY).await?;
        }
        self.kv.set_if(key, value, expected).await
    }

    async fn delete_if(&self, key: &[String], expected: Versionstamp) -> Result<bool, StoreError> {
        self.kv.delete_if(key, expected).await
    }

    async fn list(&self, under: &[String]) -> Result<Vec<Pair>, StoreError> {
        self.kv.list(under).await
    }
}

#[test]
fn a_mark_whose_listing_was_let_go_of_before_it_was_written_is_listed_again() {
    let late = StoppedClock::default();
    late.advance(DAY.saturating_mul(3));
    let kv = ForgottenMeanwhile {
        kv: FakeKv::default(),
        clock: late,
        armed: AtomicBool::new(true),
    };
    let clock = StoppedClock::default();
    let once = Once::new(&kv, &clock, prefix());
    // The `forget` meanwhile found day 0's listing with no mark yet, let
    // go of it and went on to day 2.
    assert_eq!(now(once.mark(&mail(), &id("n-1"))), Ok(true));
    let first = now(kv.get(&first_of_mail())).unwrap().unwrap();
    assert_eq!(first.value, b"0");
    let forgetting = Once::new(&kv, &kv.clock, prefix());
    assert_eq!(now(forgetting.forget(&mail(), DAY)), Ok(gone(1)));
    assert_eq!(now(once.done(&mail(), &id("n-1"))), Ok(false));
}

#[test]
fn a_value_at_a_mark_s_key_that_is_no_mark_says_nothing_was_done() {
    let kv = FakeKv::default();
    let once = Once::new(&kv, StoppedClock::default(), prefix());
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
    let once = Once::new(
        FakeKv::default(),
        StoppedClock::default(),
        vec!["tok-4f9a".to_owned()],
    );
    assert_eq!(format!("{once:?}"), "Once { .. }");
}

/// A store that makes `together` writes at once at most, and counts the
/// writes it makes one at a time and its reads.
struct Counted {
    kv: FakeKv,
    together: usize,
    reads: AtomicU32,
    writes: AtomicU32,
}

impl Current for Counted {}

impl Kv for Counted {
    async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
        self.reads.fetch_add(1, Ordering::SeqCst);
        self.kv.get(key).await
    }

    async fn set_if(
        &self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> Result<Option<Versionstamp>, StoreError> {
        self.writes.fetch_add(1, Ordering::SeqCst);
        self.kv.set_if(key, value, expected).await
    }

    async fn delete_if(&self, key: &[String], expected: Versionstamp) -> Result<bool, StoreError> {
        self.kv.delete_if(key, expected).await
    }

    async fn list(&self, under: &[String]) -> Result<Vec<Pair>, StoreError> {
        self.kv.list(under).await
    }

    fn together(&self) -> usize {
        self.together
    }

    async fn write_together(&self, writes: Vec<Write>) -> Result<Together, StoreError> {
        Write::checked(&writes, self.together)?;
        self.kv.write_together(writes).await
    }
}

#[test]
fn a_mark_is_one_write_where_the_store_makes_three_at_once() {
    // One read, of the first day, and one batch; or the same read and a
    // write each of the listing, the day, the mark and the listing again.
    for (together, alone) in [(3, 0), (2, 4)] {
        let kv = Counted {
            kv: FakeKv::default(),
            together,
            reads: AtomicU32::new(0),
            writes: AtomicU32::new(0),
        };
        let clock = StoppedClock::default();
        let once = Once::new(&kv, &clock, prefix());
        assert_eq!(now(once.mark(&mail(), &id("n-1"))), Ok(true));
        assert_eq!(kv.reads.load(Ordering::SeqCst), 1, "{together}");
        assert_eq!(kv.writes.load(Ordering::SeqCst), alone, "{together}");
        // Marked again, it is the mark it was, and is listed once.
        assert_eq!(now(once.mark(&mail(), &id("n-1"))), Ok(false));
        clock.advance(DAY.saturating_mul(3));
        assert_eq!(now(once.forget(&mail(), DAY)), Ok(gone(1)));
        assert_eq!(now(once.done(&mail(), &id("n-1"))), Ok(false));
    }
}
