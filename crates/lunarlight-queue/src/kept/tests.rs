use lunarlight_store::FailedKind;
use lunarlight_testkit::{FakeClock, FakeKv, FalselyCurrent, LaggingKv};

use super::*;
use crate::testing::{event, id, mail, mail_queue, note, now};

/// How long the tests' queue claims a message for.
const HELD_FOR: Duration = Duration::from_secs(60);

/// A queue over `kv` on `clock`, which claims `most` at a time.
fn queue<'a>(kv: &'a FakeKv, clock: &FakeClock, most: u32) -> KvQueue<&'a FakeKv, FakeClock> {
    let queue = KvQueue::new(kv, clock.clone(), HELD_FOR).unwrap();
    queue.batch(most)
}

/// Sends the notes `ids` to the tests' queue.
fn sent<K: Kv>(queue: &KvQueue<K, FakeClock>, ids: &[&str]) {
    for one in ids {
        now(mail_queue().send(queue, id(one), &note(one))).unwrap();
    }
}

/// The ids a claim hands over.
fn claimed<K: Kv>(queue: &KvQueue<K, FakeClock>) -> Vec<String> {
    let claimed = now(queue.claim(&mail())).unwrap();
    let ids = claimed
        .iter()
        .map(|delivery| delivery.id().as_str().to_owned());
    ids.collect()
}

/// The names of every key of `kv`, each its parts joined.
fn keys(kv: &FakeKv) -> Vec<String> {
    let keys = now(kv.keys(&[])).unwrap();
    keys.iter().map(|key| key.join("/")).collect()
}

fn row(state: State) -> Row {
    Row {
        state,
        attempts: 2,
        claims: 41,
        sent_at: 39,
        body: "{\"a\":\n\"\u{e9}\"}".to_owned(),
    }
}

#[test]
fn a_message_is_read_back_as_it_was_written() {
    let refused = Aside::new(AsideKind::Refused, "no such\npage, \u{e9}");
    for state in [State::Waiting(7), State::Done(-1), State::Aside(9, refused)] {
        let row = row(state);
        assert!(Row::read(&row.written()).as_ref() == Some(&row));
    }
    let waiting = String::from_utf8(row(State::Waiting(7)).written()).unwrap();
    assert!(
        waiting.starts_with("lunarlight-queue-1 waiting 7 2 41 39 0\n{"),
        "{waiting}"
    );
}

#[test]
fn what_is_no_message_is_refused_as_something_else_s() {
    for value in [
        &b"\xff"[..],
        b"",
        b"lunarlight-queue-1 waiting 7 2 41 39 0",
        b"lunarlight-queue-2 waiting 7 2 41 39 0\n{}",
        b"lunarlight-queue-1 waiting 7 2 41 39\n{}",
        b"lunarlight-queue-1 waiting 7 2 41 39 0 1\n{}",
        b"lunarlight-queue-1 waiting x 2 41 39 0\n{}",
        b"lunarlight-queue-1 waiting 7 -2 41 39 0\n{}",
        b"lunarlight-queue-1 waiting 7 2 x 39 0\n{}",
        b"lunarlight-queue-1 waiting 7 2 41 x 0\n{}",
        b"lunarlight-queue-1 refused 7 2 41 39 3\n{}",
        b"lunarlight-queue-1 gone 7 2 41 39 0\n{}",
    ] {
        assert!(Row::read(value).is_none(), "{value:?}");
    }
    let (kv, clock) = (FakeKv::default(), FakeClock::default());
    let queue = queue(&kv, &clock, 2);
    let key = queue.key(HELD, &mail(), &id("a"));
    now(kv.set_if(&key, b"{}".to_vec(), None)).unwrap();
    let refused = now(queue.claim(&mail())).unwrap_err();
    assert_eq!(refused.failed(), FailedKind::Refused);
    let mark = queue.key(DONE, &mail(), &id("a"));
    now(kv.set_if(&mark, b"lunarlight-queue-1".to_vec(), None)).unwrap();
    assert!(now(queue.forget(&mail(), Duration::ZERO)).is_err());
}

#[test]
fn a_queue_is_made_only_where_a_claim_lasts_and_one_consumer_wins() {
    let clock = FakeClock::default();
    let short = Duration::from_micros(999);
    let none = KvQueue::new(FakeKv::default(), clock.clone(), short).unwrap_err();
    assert_eq!((none, none.kind()), (Unkept::NoVisibility, "no_visibility"));
    assert_eq!(none.to_string(), NoVisibility.to_string());
    let unproven = KvQueue::new(FakeKv::unproven(), clock.clone(), HELD_FOR).unwrap_err();
    assert_eq!((unproven, unproven.kind()), (Unkept::Unproven, "unproven"));
    assert!(unproven.to_string().contains("one of several writers"));
    assert_eq!(
        lunarlight_said::Says::said(&none).json(),
        r#"{"id":"queue.no_visibility","arguments":{}}"#
    );
    assert_eq!(
        lunarlight_said::Says::said(&unproven).json(),
        r#"{"id":"queue.unproven","arguments":{}}"#
    );
    let shared = KvQueue::shared(FakeKv::unproven(), clock.clone(), HELD_FOR).unwrap();
    assert!(!shared.is_one_consumer_s());
    assert!(KvQueue::shared(FakeKv::default(), clock.clone(), short).is_err());
    let least = KvQueue::new(FakeKv::default(), clock, Duration::from_millis(1)).unwrap();
    assert!(least.is_one_consumer_s() && least.lasts());
    assert_eq!(least.most(), 10);
    assert_eq!(least.batch(0).most(), 1);
}

#[test]
fn a_queue_in_memory_says_that_it_does_not_last() {
    let clock = FakeClock::default();
    let queue = KvQueue::in_memory(clock, HELD_FOR).unwrap();
    assert!(!queue.lasts());
    sent(&queue, &["a"]);
    assert_eq!(claimed(&queue), ["a"]);
    assert_eq!(
        format!("{queue:?}"),
        "KvQueue { visibility: 60000, remembered: 3600000, batch: 10, lasts: false, .. }"
    );
    assert!(KvQueue::in_memory(FakeClock::default(), Duration::ZERO).is_err());
}

#[test]
fn one_done_leaves_its_mark_alone_until_it_is_forgotten() {
    let (kv, clock) = (FakeKv::default(), FakeClock::default());
    let queue = queue(&kv, &clock, 2).under(vec!["notes".to_owned()]);
    sent(&queue, &["a"]);
    assert_eq!(keys(&kv), ["notes/held/mail/a"]);
    let delivery = now(queue.claim(&mail())).unwrap().remove(0);
    assert!(now(queue.settle(&mail(), &delivery.claim(), &Verdict::Done)).unwrap());
    assert_eq!(keys(&kv), ["notes/done/mail/a"]);
    sent(&queue, &["a"]);
    assert_eq!(keys(&kv), ["notes/done/mail/a"]);
    clock.advance(Duration::from_millis(2));
    let forgotten = |older: u64| now(queue.forget(&mail(), Duration::from_millis(older))).unwrap();
    assert_eq!(forgotten(2), 0);
    assert_eq!(forgotten(1), 1);
    assert_eq!(keys(&kv), Vec::<String>::new());
}

/// Leaves the message `a` as a consumer that stopped once it had written that
/// its work was done does.
fn stopped(kv: &FakeKv, queue: &KvQueue<&FakeKv, FakeClock>) {
    let key = queue.key(HELD, &mail(), &id("a"));
    let held = now(kv.get(&key)).unwrap().unwrap();
    let mut row = Row::read(&held.value).unwrap();
    row.state = State::Done(5);
    now(kv.set_if(&key, row.written(), Some(held.versionstamp)))
        .unwrap()
        .unwrap();
}

#[test]
fn one_done_whose_consumer_stopped_is_tidied_by_the_next_claim() {
    let (kv, clock) = (FakeKv::default(), FakeClock::default());
    let queue = queue(&kv, &clock, 2);
    sent(&queue, &["a"]);
    stopped(&kv, &queue);
    // It is sent again before anybody tidied it, and is known all the same.
    sent(&queue, &["a"]);
    assert_eq!(claimed(&queue), Vec::<String>::new());
    assert_eq!(keys(&kv), ["lunarlight-queue/done/mail/a"]);
    let mark = now(kv.get(&queue.key(DONE, &mail(), &id("a")))).unwrap();
    assert_eq!(mark.unwrap().value, b"lunarlight-queue-1 5");
}

#[test]
fn one_sent_again_beside_its_mark_is_let_go_of_by_whoever_claims_it() {
    let (kv, clock) = (FakeKv::default(), FakeClock::default());
    let queue = queue(&kv, &clock, 2);
    sent(&queue, &["a"]);
    // Its sender stopped before it looked for the mark.
    let mark = queue.key(DONE, &mail(), &id("a"));
    now(kv.set_if(&mark, b"lunarlight-queue-1 5".to_vec(), None)).unwrap();
    assert_eq!(claimed(&queue), Vec::<String>::new());
    assert_eq!(keys(&kv), ["lunarlight-queue/done/mail/a"]);
}

/// Reads `key` of `kv` until what it answers is what is there: a store that lags
/// lists a key as it answers it.
fn caught_up(kv: &FalselyCurrent, key: &[String], late: usize) {
    for _ in 0..late {
        now(kv.get(key)).unwrap();
    }
}

/// Why a store is asked for that is `Current`: a consumer that does not read its
/// own claim back cannot say that the work is done.
#[test]
fn over_a_store_that_lags_work_that_was_done_is_handed_over_again() {
    for (late, settled, again) in [(0, true, 0), (2, false, 1)] {
        let (kv, clock) = (FalselyCurrent(LaggingKv::new(late)), FakeClock::default());
        let queue = KvQueue::new(&kv, clock.clone(), HELD_FOR).unwrap();
        let held = queue.key(HELD, &mail(), &id("a"));
        sent(&queue, &["a"]);
        caught_up(&kv, &held, late);
        let delivery = now(queue.claim(&mail())).unwrap().remove(0);
        let told = now(queue.settle(&mail(), &delivery.claim(), &Verdict::Done));
        assert_eq!(told, Ok(settled), "{late}");
        caught_up(&kv, &held, late);
        clock.advance(HELD_FOR);
        assert_eq!(claimed(&queue).len(), again, "{late}");
    }
}

/// And one that does not see the mark of what was done takes it for new.
#[test]
fn over_a_store_that_lags_an_id_sent_twice_is_done_twice() {
    for (late, again) in [(0, 0), (2, 1)] {
        let (kv, clock) = (FalselyCurrent(LaggingKv::new(late)), FakeClock::default());
        let queue = KvQueue::new(&kv, clock, HELD_FOR).unwrap();
        let held = queue.key(HELD, &mail(), &id("a"));
        sent(&queue, &["a"]);
        caught_up(&kv, &held, late);
        let delivery = now(queue.claim(&mail())).unwrap().remove(0);
        caught_up(&kv, &held, late);
        let told = now(queue.settle(&mail(), &delivery.claim(), &Verdict::Done));
        assert_eq!(told, Ok(true), "{late}");
        sent(&queue, &["a"]);
        caught_up(&kv, &held, late);
        assert_eq!(claimed(&queue).len(), again, "{late}");
    }
}

/// A store that takes `step` of `clock` to read a value, and fails each write
/// at a key that has the part `breaks`, and each reading of the keys under it.
struct Failing<'a> {
    kv: &'a FakeKv,
    clock: FakeClock,
    step: Duration,
    breaks: &'static str,
}

impl Failing<'_> {
    /// Fails where `key` has the part that is broken.
    fn broken(&self, key: &[String]) -> Result<(), StoreError> {
        if key.iter().any(|part| part == self.breaks) {
            return Err(StoreError::unavailable("no answer"));
        }
        Ok(())
    }
}

impl Current for Failing<'_> {}

impl Kv for Failing<'_> {
    async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
        self.clock.advance(self.step);
        self.kv.get(key).await
    }

    async fn set_if(
        &self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> Result<Option<Versionstamp>, StoreError> {
        self.broken(key)?;
        self.kv.set_if(key, value, expected).await
    }

    async fn delete_if(&self, key: &[String], expected: Versionstamp) -> Result<bool, StoreError> {
        self.kv.delete_if(key, expected).await
    }

    async fn list(&self, prefix: &[String]) -> Result<Vec<lunarlight_store::Pair>, StoreError> {
        self.broken(prefix)?;
        self.kv.list(prefix).await
    }
}

/// A queue over `kv` on `clock` whose store is slow and fails as told.
fn failing<'a>(
    kv: &'a FakeKv,
    clock: &FakeClock,
    step: Duration,
    breaks: &'static str,
) -> KvQueue<Failing<'a>, FakeClock> {
    let store = Failing {
        kv,
        clock: clock.clone(),
        step,
        breaks,
    };
    KvQueue::new(store, clock.clone(), HELD_FOR).unwrap()
}

#[test]
fn a_message_is_held_for_its_whole_while_however_long_the_queue_took_to_read() {
    let (kv, clock) = (FakeKv::default(), FakeClock::default());
    let quick = queue(&kv, &clock, 2);
    sent(&quick, &["a", "b"]);
    // Two values are read and the place among the marks, and a mark looked for
    // as each is claimed: the first is claimed at sixty seconds, and the second
    // at eighty.
    let slow = failing(&kv, &clock, Duration::from_secs(20), "");
    assert_eq!(claimed(&slow), ["a", "b"]);
    assert_eq!(claimed(&quick), Vec::<String>::new());
    clock.advance(Duration::from_secs(20));
    assert_eq!(claimed(&quick), ["a"]);
}

#[test]
fn those_claimed_before_the_store_failed_are_handed_over() {
    let (kv, clock) = (FakeKv::default(), FakeClock::default());
    sent(&queue(&kv, &clock, 2), &["a", "b"]);
    let failing = failing(&kv, &clock, Duration::ZERO, "b");
    assert_eq!(claimed(&failing), ["a"]);
    let failed = now(failing.claim(&mail())).unwrap_err();
    assert_eq!(failed.failed(), FailedKind::Unavailable);
}

#[test]
fn a_verdict_that_could_not_be_tidied_after_is_written_all_the_same() {
    let (kv, clock) = (FakeKv::default(), FakeClock::default());
    let queue = failing(&kv, &clock, Duration::ZERO, DONE);
    sent(&queue, &["a"]);
    let delivery = now(queue.claim(&mail())).unwrap().remove(0);
    assert_eq!(
        now(queue.settle(&mail(), &delivery.claim(), &Verdict::Done)),
        Ok(true)
    );
    assert_eq!(keys(&kv), ["lunarlight-queue/held/mail/a"]);
    // It keeps no other from being claimed, and is not claimed itself.
    sent(&queue, &["b"]);
    assert_eq!(claimed(&queue), ["b"]);
}

#[test]
fn a_queue_longer_than_a_page_is_read_whole_and_a_batch_of_it_handed_over() {
    let (kv, clock) = (FakeKv::default(), FakeClock::default());
    let queue = queue(&kv, &clock, 3);
    let ids: Vec<String> = (0..=PAGE).map(|n| format!("n{n:03}")).collect();
    for one in ids.iter().rev() {
        sent(&queue, &[one]);
        clock.advance(Duration::from_millis(1));
    }
    // The first sent is the last key of the last page.
    assert_eq!(claimed(&queue), ["n100", "n099", "n098"]);
}

/// Has the notes `ids` sent and their work done.
fn done<K: Kv>(queue: &KvQueue<K, FakeClock>, ids: &[&str]) {
    sent(queue, ids);
    for delivery in now(queue.claim(&mail())).unwrap() {
        let settled = now(queue.settle(&mail(), &delivery.claim(), &Verdict::Done));
        assert_eq!(settled, Ok(true));
    }
}

/// How many marks of messages that are done `kv` keeps.
fn marks(kv: &FakeKv) -> usize {
    now(kv.keys(&["lunarlight-queue".to_owned(), DONE.to_owned()]))
        .unwrap()
        .len()
}

#[test]
fn a_queue_that_runs_for_long_keeps_no_more_marks_than_its_bound() {
    let (kv, clock) = (FakeKv::default(), FakeClock::default());
    let mut most = 0;
    // Two messages are done each second, so twenty in the while it remembers.
    for second in 0..300 {
        // Each poll is a process of its own, which knows what the store does.
        let queue = queue(&kv, &clock, 2).remembering(Duration::from_secs(10));
        let ids = ["a", "b"].map(|one| format!("{:03}{one}", (second * 7) % 300));
        done(&queue, &ids.each_ref().map(String::as_str));
        assert_eq!(claimed(&queue), Vec::<String>::new());
        most = most.max(marks(&kv));
        clock.advance(Duration::from_secs(1));
    }
    assert!((20..=44).contains(&most), "{most} marks were kept");
}

#[test]
fn what_is_done_is_remembered_for_its_while_and_let_go_of_after() {
    let (kv, clock) = (FakeKv::default(), FakeClock::default());
    let queue = queue(&kv, &clock, 2).remembering(HELD_FOR);
    done(&queue, &["a"]);
    clock.advance(HELD_FOR);
    done(&queue, &["b"]);
    let both = [
        "lunarlight-queue/done/mail/a",
        "lunarlight-queue/done/mail/b",
    ];
    assert_eq!(keys(&kv), both);
    clock.advance(Duration::from_millis(1));
    // A claim that finds nothing due looks at no mark.
    assert_eq!(claimed(&queue), Vec::<String>::new());
    assert_eq!(keys(&kv), both);
    done(&queue, &["c"]);
    assert_eq!(
        keys(&kv),
        [
            "lunarlight-queue/done/mail/b",
            "lunarlight-queue/done/mail/c"
        ]
    );
}

#[test]
fn a_store_remembers_for_a_day_and_the_memory_for_an_hour() {
    let clock = FakeClock::default();
    let kept = KvQueue::new(FakeKv::default(), clock.clone(), HELD_FOR).unwrap();
    assert_eq!(kept.remembered, 86_400_000);
    let memory = KvQueue::in_memory(clock, HELD_FOR).unwrap();
    assert_eq!(memory.remembered, 3_600_000);
}

#[test]
fn a_place_that_cannot_be_read_from_is_let_go_of() {
    let other = Cursor::after(&["other".to_owned()], &["other", "a"].map(str::to_owned));
    for place in ["no cursor".to_owned(), other.unwrap().expose()] {
        let (kv, clock) = (FakeKv::default(), FakeClock::default());
        let queue = queue(&kv, &clock, 2).remembering(HELD_FOR);
        done(&queue, &["a"]);
        clock.advance(HELD_FOR * 2);
        let key = ["lunarlight-queue", PLACE, "mail"].map(str::to_owned);
        now(kv.set_if(&key, place.into_bytes(), None)).unwrap();
        done(&queue, &["b"]);
        done(&queue, &["c"]);
        assert_eq!(
            keys(&kv),
            [
                "lunarlight-queue/done/mail/b",
                "lunarlight-queue/done/mail/c"
            ]
        );
    }
}

#[test]
fn those_set_aside_are_listed_by_their_instants_and_then_by_their_ids() {
    let (kv, clock) = (FakeKv::default(), FakeClock::default());
    let queue = queue(&kv, &clock, 5);
    let moment = Duration::from_millis(1);
    let set_aside = |ids: &[&str]| {
        for one in ids {
            sent(&queue, &[*one]);
            clock.advance(moment);
        }
        for delivery in now(queue.claim(&mail())).unwrap() {
            let reason = format!("no {}", delivery.id().as_str());
            let verdict = Verdict::Aside(Aside::new(AsideKind::Refused, reason));
            assert!(now(queue.settle(&mail(), &delivery.claim(), &verdict)).unwrap());
        }
        clock.advance(moment);
    };
    set_aside(&["z"]);
    // Set aside at one instant, and sent from the last id to the first.
    set_aside(&["c", "b", "a"]);
    done(&queue, &["d"]);
    sent(&queue, &["e"]);
    let listed = |most| -> Vec<String> {
        let letters = now(queue.aside(&mail(), most)).unwrap();
        let told = letters.iter().map(|letter| {
            let (id, reason) = (letter.id().as_str(), letter.aside().reason());
            let outgoing = mail_queue().outgoing(letter.id().clone(), &note(id));
            assert_eq!(letter.body(), Some(outgoing.unwrap().envelope().as_str()));
            format!(
                "{} {id} {} {reason}",
                letter.queue().as_str(),
                letter.attempts()
            )
        });
        told.collect()
    };
    let all = [
        "mail z 1 no z",
        "mail a 1 no a",
        "mail b 1 no b",
        "mail c 1 no c",
    ];
    assert_eq!(listed(10), all);
    assert_eq!(listed(2), all[..2]);
    assert_eq!(listed(0), Vec::<String>::new());
}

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

/// Six marks, `a` to `f`, older than a minute.
fn aged() -> (FakeKv, FakeClock) {
    let (kv, clock) = (FakeKv::default(), FakeClock::default());
    let queue = queue(&kv, &clock, 2);
    for ids in [["a", "b"], ["c", "d"], ["e", "f"]] {
        done(&queue, &ids);
    }
    assert_eq!(marks(&kv), 6);
    clock.advance(HELD_FOR.saturating_mul(2));
    (kv, clock)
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
    let left = ["a", "b", "c", "d", "x"].map(|id| format!("lunarlight-queue/done/mail/{id}"));
    assert_eq!(keys(&kv), left);
}

#[test]
fn a_verdict_is_not_written_where_another_consumer_wrote_the_message_first() {
    let (kv, clock) = (FakeKv::default(), FakeClock::default());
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
fn marks_are_let_go_of_where_the_place_cannot_be_written() {
    let (kv, clock) = aged();
    let queue = failing(&kv, &clock, Duration::ZERO, PLACE);
    done(&queue.batch(2).remembering(HELD_FOR), &["x"]);
    let left = ["e", "f", "x"].map(|id| format!("lunarlight-queue/done/mail/{id}"));
    assert_eq!(keys(&kv), left);
}

#[test]
fn one_done_longer_ago_than_is_remembered_leaves_no_mark() {
    let (kv, clock) = (FakeKv::default(), FakeClock::default());
    let queue = queue(&kv, &clock, 2).remembering(HELD_FOR);
    let key = queue.key(HELD, &mail(), &id("a"));
    for (ago, left) in [(HELD_FOR, 1), (HELD_FOR + Duration::from_millis(1), 0)] {
        let row = row(State::Done(queue.now()));
        assert!(now(kv.set_if(&key, row.written(), None)).unwrap().is_some());
        clock.advance(ago);
        assert_eq!(claimed(&queue), Vec::<String>::new());
        assert_eq!(marks(&kv), left);
        assert_eq!(now(kv.get(&key)).unwrap(), None);
        for mark in now(kv.list(&queue.of(DONE, &mail()))).unwrap() {
            let at = now(kv.get(&mark.key)).unwrap().unwrap().versionstamp;
            assert!(now(kv.delete_if(&mark.key, at)).unwrap());
        }
    }
}

#[test]
fn a_batch_of_more_than_a_page_looks_at_more_marks_than_a_page() {
    let (kv, clock) = (FakeKv::default(), FakeClock::default());
    let ids: Vec<String> = (0..150).map(|n| format!("n{n:03}")).collect();
    let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
    let queue = queue(&kv, &clock, 150).remembering(HELD_FOR);
    done(&queue, &ids);
    assert_eq!(marks(&kv), 150);
    clock.advance(HELD_FOR * 2);
    done(&queue, &["z"]);
    assert_eq!(keys(&kv), ["lunarlight-queue/done/mail/z"]);
}

#[test]
fn a_sending_that_fails_has_sent_those_before_it() {
    let clock = FakeClock::default();
    let queue = KvQueue::new(MemoryKv::holding(1_000), clock, HELD_FOR).unwrap();
    let (mail_queue, long) = (mail_queue(), "x".repeat(1_000));
    let messages = [("a", "a"), ("b", long.as_str())];
    let messages = messages.map(|(one, text)| mail_queue.outgoing(id(one), &note(text)).unwrap());
    let failed = now(queue.send(mail_queue.name(), messages.to_vec())).unwrap_err();
    assert_eq!(failed.reason(), crate::SenderErrorKind::Unavailable);
    assert_eq!(claimed(&queue), ["a"]);
}

#[test]
fn a_message_is_kept_as_the_event_it_was_sent_as() {
    let (kv, clock) = (FakeKv::default(), FakeClock::default());
    let queue = queue(&kv, &clock, 2);
    sent(&queue, &["a"]);
    let delivery = now(queue.claim(&mail())).unwrap().remove(0);
    assert_eq!(delivery.body(), event("a", r#"{"text":"a","count":1}"#));
}
