use std::sync::atomic::{AtomicUsize, Ordering};

use lunarlight_store::{FailedKind, Page};
use lunarlight_testkit::conformance::together;
use lunarlight_testkit::{FakeKv, FalselyCurrent, LaggingKv, StoppedClock, a_turn};

use super::written::{instant, read_instant};
use super::*;
use crate::testing::{event, id, mail, mail_queue, note, now};

mod entries;

/// How long the tests' queue claims a message for.
const HELD_FOR: Duration = Duration::from_secs(60);

/// A queue over `kv` on `clock`, which claims `most` at a time.
fn queue<'a>(kv: &'a FakeKv, clock: &StoppedClock, most: u32) -> KvQueue<&'a FakeKv, StoppedClock> {
    let queue = KvQueue::new(kv, clock.clone(), HELD_FOR).unwrap();
    queue.batch(most)
}

/// Sends the notes `ids` to the tests' queue.
fn sent<K: Kv>(queue: &KvQueue<K, StoppedClock>, ids: &[&str]) {
    for one in ids {
        now(mail_queue().send(queue, id(one), &note(one))).unwrap();
    }
}

/// The ids a claim hands over.
fn claimed<K: Kv>(queue: &KvQueue<K, StoppedClock>) -> Vec<String> {
    let claimed = now(queue.claim(&mail())).unwrap();
    let ids = claimed
        .iter()
        .map(|delivery| delivery.id().as_str().to_owned());
    ids.collect()
}

/// The names of every key of the tests' queue in `kv`, each its parts joined.
fn keys(kv: &FakeKv) -> Vec<String> {
    let keys = now(kv.keys(&[mail().as_str().to_owned()])).unwrap();
    keys.iter().map(|key| key.join("/")).collect()
}

/// The entries of the index of the tests' queue in `kv`, each its key's parts
/// joined.
fn entries(kv: &FakeKv) -> Vec<String> {
    let under = ["mail", "lunarlight-queue", DUE].map(str::to_owned);
    let keys = now(kv.keys(&under)).unwrap();
    keys.iter().map(|key| key.join("/")).collect()
}

/// The entry of the message `one` of the tests' queue, due at `at`, sent at
/// `sent_at`, of its claim `claims`.
fn due(one: &str, at: i64, sent_at: i64, claims: i64) -> Due {
    Due {
        at,
        sent_at,
        id: id(one),
        claims,
    }
}

/// The name of the key of `entry`, under the tests' queue, as [`entries`]
/// tells it.
fn listed(entry: &Due) -> String {
    format!("mail/lunarlight-queue/due/{}", entry.parts().join("/"))
}

/// Writes `value` at `key` of `kv`, where nothing is.
fn put(kv: &FakeKv, key: &[String], value: &[u8]) {
    assert!(now(kv.set_if(key, value.to_vec(), None)).unwrap().is_some());
}

/// Lets go of `key` of `kv`, which is there.
fn removed(kv: &FakeKv, key: &[String]) {
    let held = now(kv.get(key)).unwrap().unwrap();
    assert!(now(kv.delete_if(key, held.versionstamp)).unwrap());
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
}

#[test]
fn an_instant_is_written_in_digits_whose_order_is_that_of_time() {
    let instants = [i64::MIN, -1, 0, 1, 60_000, i64::MAX];
    let written = instants.map(instant);
    assert_eq!(
        written[..4],
        [
            "0000000000000000",
            "7fffffffffffffff",
            "8000000000000000",
            "8000000000000001"
        ]
    );
    assert_eq!(written[5], "ffffffffffffffff");
    assert!(written.is_sorted());
    let read: Vec<Option<i64>> = written.iter().map(|digits| read_instant(digits)).collect();
    assert_eq!(read, instants.map(Some));
    for digits in [
        "",
        "800000000000000",
        "80000000000000000",
        "800000000000000A",
        "+00000000000000a",
        "-000000000000001",
        "g000000000000000",
    ] {
        assert_eq!(read_instant(digits), None, "{digits}");
    }
}

#[test]
fn an_entry_is_read_from_its_key_alone() {
    let (kv, clock) = (FakeKv::default(), StoppedClock::default());
    let queue = queue(&kv, &clock, 2);
    let under = queue.of(DUE, &mail());
    let entry = due("a", -5, 7, 9);
    let key = queue.entry(&mail(), &entry);
    assert_eq!(Due::read(&under, &key), Some(entry.clone()));
    let [at, sent_at, one, claims] = entry.parts();
    let with = |parts: [&str; 4]| {
        let mut key = under.clone();
        key.extend(parts.map(str::to_owned));
        key
    };
    let (mut longer, mut shorter) = (key.clone(), key.clone());
    longer.push("x".to_owned());
    shorter.pop();
    for refused in [
        with([at.as_str(), sent_at.as_str(), "no id", claims.as_str()]),
        with(["8", sent_at.as_str(), one.as_str(), claims.as_str()]),
        with([at.as_str(), "x", one.as_str(), claims.as_str()]),
        with([at.as_str(), sent_at.as_str(), one.as_str(), "X"]),
        longer,
        shorter,
    ] {
        assert_eq!(Due::read(&under, &refused), None, "{refused:?}");
    }
    let other = queue.of(DUE, &QueueName::new("other").unwrap());
    assert_eq!(Due::read(&other, &key), None);
    // Only a message that waits has one, of what it waits under.
    let waiting = Row {
        sent_at: 7,
        claims: 9,
        ..row(State::Waiting(-5))
    };
    assert_eq!(Due::of(&id("a"), &waiting), Some(entry));
    assert_eq!(Due::of(&id("a"), &row(State::Done(-5))), None);
    let refused = Aside::new(AsideKind::Refused, "no");
    assert_eq!(Due::of(&id("a"), &row(State::Aside(-5, refused))), None);
}

#[test]
fn a_value_that_is_no_message_stops_no_claim_and_is_set_aside_until_let_go_of() {
    let (kv, clock) = (FakeKv::default(), StoppedClock::default());
    let queue = queue(&kv, &clock, 2);
    // Another program's value under the id `z`, with an entry that leads to it,
    // and a key in the index that is no entry.
    put(&kv, &queue.key(HELD, &mail(), &id("z")), b"{}");
    put(
        &kv,
        &queue.entry(&mail(), &due("z", 0, 0, 0)),
        MARK.as_bytes(),
    );
    let mut foreign = queue.of(DUE, &mail());
    foreign.push("0".to_owned());
    put(&kv, &foreign, b"x");
    sent(&queue, &["b"]);
    let claim = now(queue.claim(&mail())).unwrap().remove(0).claim();
    assert_eq!(entries(&kv), [listed(&due("b", 60_000, 0, 1))]);
    let refused = Verdict::Aside(Aside::new(AsideKind::Refused, "no"));
    assert_eq!(now(queue.settle(&mail(), &claim, &refused)), Ok(true));
    // It is told of first, with no body, as nothing can take it up.
    let letters = now(queue.aside(&mail(), 10)).unwrap();
    let told: Vec<(&str, bool, u32, AsideKind)> = letters
        .iter()
        .map(|letter| {
            let (body, kind) = (letter.body().is_some(), letter.aside().kind());
            (letter.id().as_str(), body, letter.attempts(), kind)
        })
        .collect();
    assert_eq!(
        told,
        [
            ("z", false, 0, AsideKind::Unreadable),
            ("b", true, 1, AsideKind::Refused)
        ]
    );
    let reason = letters.first().map(|letter| letter.aside().reason());
    assert_eq!(reason, Some(UNREADABLE));
    assert_eq!(now(queue.revive(&mail(), &id("z"))), Ok(false));
    assert_eq!(now(queue.revive_all(&mail())), Ok(1));
    let claim = now(queue.claim(&mail())).unwrap().remove(0).claim();
    // A message another program wrote over is no longer its claim's.
    let key = queue.key(HELD, &mail(), &id("b"));
    let held = now(kv.get(&key)).unwrap().unwrap();
    let over = now(kv.set_if(&key, b"{}".to_vec(), Some(held.versionstamp)));
    assert!(over.unwrap().is_some());
    assert_eq!(
        now(queue.settle(&mail(), &claim, &Verdict::Done)),
        Ok(false)
    );
    for one in ["z", "b"] {
        assert_eq!(now(queue.discard(&mail(), &id(one))), Ok(true), "{one}");
    }
    assert_eq!(now(queue.aside(&mail(), 10)), Ok(Vec::new()));
    assert_eq!(claimed(&queue), Vec::<String>::new());
}

#[test]
fn a_key_among_the_messages_or_their_marks_that_is_no_message_s_is_passed_over() {
    let (kv, clock) = (FakeKv::default(), StoppedClock::default());
    let queue = queue(&kv, &clock, 2);
    let mut deeper = queue.key(HELD, &mail(), &id("a"));
    deeper.push("b".to_owned());
    let mut spaced = queue.of(HELD, &mail());
    spaced.push("no id".to_owned());
    for key in [&deeper, &spaced] {
        put(&kv, key, b"{}");
    }
    put(&kv, &queue.key(DONE, &mail(), &id("x")), MARK.as_bytes());
    done(&queue, &["y"]);
    assert_eq!(now(queue.aside(&mail(), 10)), Ok(Vec::new()));
    assert_eq!(now(queue.revive_all(&mail())), Ok(0));
    assert_eq!(now(queue.discard(&mail(), &id("a"))), Ok(false));
    clock.advance(Duration::from_millis(1));
    assert_eq!(now(queue.forget(&mail(), Duration::ZERO)), Ok(1));
    assert_eq!(claimed(&queue), Vec::<String>::new());
    let left = keys(&kv);
    for kept in [
        "mail/lunarlight-queue/done/x",
        "mail/lunarlight-queue/held/a/b",
        "mail/lunarlight-queue/held/no id",
    ] {
        assert!(left.contains(&kept.to_owned()), "{left:?}");
    }
}

#[test]
fn a_queue_is_made_only_where_a_claim_lasts_and_one_consumer_wins() {
    let clock = StoppedClock::default();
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
    let clock = StoppedClock::default();
    let queue = KvQueue::in_memory(clock, HELD_FOR).unwrap();
    assert!(!queue.lasts());
    sent(&queue, &["a"]);
    assert_eq!(claimed(&queue), ["a"]);
    assert_eq!(
        format!("{queue:?}"),
        "KvQueue { visibility: 60000, remembered: 3600000, batch: 10, lasts: false, .. }"
    );
    assert!(KvQueue::in_memory(StoppedClock::default(), Duration::ZERO).is_err());
}

#[test]
fn one_done_leaves_its_mark_alone_until_it_is_forgotten() {
    let (kv, clock) = (FakeKv::default(), StoppedClock::default());
    let queue = queue(&kv, &clock, 2).under(vec!["notes".to_owned()]);
    sent(&queue, &["a"]);
    // Its entry: due at the epoch, sent then, and of the claim it was sent with.
    let entry = "mail/notes/due/8000000000000000/8000000000000000/a/8000000000000000";
    assert_eq!(keys(&kv), [entry, "mail/notes/held/a"]);
    let delivery = now(queue.claim(&mail())).unwrap().remove(0);
    assert!(now(queue.settle(&mail(), &delivery.claim(), &Verdict::Done)).unwrap());
    assert_eq!(keys(&kv), ["mail/notes/done/a"]);
    sent(&queue, &["a"]);
    assert_eq!(keys(&kv), ["mail/notes/done/a"]);
    clock.advance(Duration::from_millis(2));
    let forgotten = |older: u64| now(queue.forget(&mail(), Duration::from_millis(older))).unwrap();
    assert_eq!(forgotten(2), 0);
    assert_eq!(forgotten(1), 1);
    assert_eq!(keys(&kv), Vec::<String>::new());
    // Its name stays in the index under its prefix, and in no other's.
    assert_eq!(now(queue.names()).unwrap(), [mail()]);
    let other = self::queue(&kv, &clock, 2);
    assert_eq!(now(other.names()).unwrap(), Vec::<QueueName>::new());
}

/// Leaves the message `one` as a consumer that stopped once it had written that
/// its work was done does.
fn stopped(kv: &FakeKv, queue: &KvQueue<&FakeKv, StoppedClock>, one: &str) {
    let key = queue.key(HELD, &mail(), &id(one));
    let held = now(kv.get(&key)).unwrap().unwrap();
    let mut row = Row::read(&held.value).unwrap();
    row.state = State::Done(5);
    now(kv.set_if(&key, row.written(), Some(held.versionstamp)))
        .unwrap()
        .unwrap();
}

#[test]
fn one_done_whose_consumer_stopped_is_tidied_by_the_next_claim() {
    let (kv, clock) = (FakeKv::default(), StoppedClock::default());
    let queue = queue(&kv, &clock, 2);
    sent(&queue, &["a"]);
    stopped(&kv, &queue, "a");
    // It is sent again before anybody tidied it, and is known all the same.
    sent(&queue, &["a"]);
    assert_eq!(claimed(&queue), Vec::<String>::new());
    assert_eq!(keys(&kv), ["mail/lunarlight-queue/done/a"]);
    let mark = now(kv.get(&queue.key(DONE, &mail(), &id("a")))).unwrap();
    assert_eq!(mark.unwrap().value, b"lunarlight-queue-1 5");
}

#[test]
fn one_sent_again_beside_its_mark_is_let_go_of_by_whoever_claims_it() {
    let (kv, clock) = (FakeKv::default(), StoppedClock::default());
    let queue = queue(&kv, &clock, 2);
    sent(&queue, &["a"]);
    // Its sender stopped before it looked for the mark.
    let mark = queue.key(DONE, &mail(), &id("a"));
    now(kv.set_if(&mark, b"lunarlight-queue-1 5".to_vec(), None)).unwrap();
    assert_eq!(claimed(&queue), Vec::<String>::new());
    assert_eq!(keys(&kv), ["mail/lunarlight-queue/done/a"]);
}

/// Reads `key` of `kv` until what it answers is what is there: a store that lags
/// lists a key as it answers it, an entry of the index among them.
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
        let (kv, clock) = (
            FalselyCurrent(LaggingKv::new(late)),
            StoppedClock::default(),
        );
        let queue = KvQueue::new(&kv, clock.clone(), HELD_FOR).unwrap();
        let held = queue.key(HELD, &mail(), &id("a"));
        let sent_one = queue.entry(&mail(), &due("a", 0, 0, 0));
        let claimed_one = queue.entry(&mail(), &due("a", 60_000, 0, 1));
        sent(&queue, &["a"]);
        for key in [&held, &sent_one] {
            caught_up(&kv, key, late);
        }
        let delivery = now(queue.claim(&mail())).unwrap().remove(0);
        let told = now(queue.settle(&mail(), &delivery.claim(), &Verdict::Done));
        assert_eq!(told, Ok(settled), "{late}");
        for key in [&held, &sent_one, &claimed_one] {
            caught_up(&kv, key, late);
        }
        clock.advance(HELD_FOR);
        assert_eq!(claimed(&queue).len(), again, "{late}");
    }
}

/// And one that does not see the mark of what was done takes it for new.
#[test]
fn over_a_store_that_lags_an_id_sent_twice_is_done_twice() {
    for (late, again) in [(0, 0), (2, 1)] {
        let (kv, clock) = (
            FalselyCurrent(LaggingKv::new(late)),
            StoppedClock::default(),
        );
        let queue = KvQueue::new(&kv, clock, HELD_FOR).unwrap();
        let held = queue.key(HELD, &mail(), &id("a"));
        let sent_one = queue.entry(&mail(), &due("a", 0, 0, 0));
        let claimed_one = queue.entry(&mail(), &due("a", 60_000, 0, 1));
        sent(&queue, &["a"]);
        for key in [&held, &sent_one] {
            caught_up(&kv, key, late);
        }
        let delivery = now(queue.claim(&mail())).unwrap().remove(0);
        for key in [&held, &sent_one, &claimed_one] {
            caught_up(&kv, key, late);
        }
        let told = now(queue.settle(&mail(), &delivery.claim(), &Verdict::Done));
        assert_eq!(told, Ok(true), "{late}");
        sent(&queue, &["a"]);
        for key in [&held, &sent_one] {
            caught_up(&kv, key, late);
        }
        assert_eq!(claimed(&queue).len(), again, "{late}");
    }
}

/// A store that takes `step` of `clock` to read a value, and fails each write
/// at a key that has the part `breaks`, and each reading of the keys under it.
struct Failing<'a> {
    kv: &'a FakeKv,
    clock: StoppedClock,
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
    clock: &StoppedClock,
    step: Duration,
    breaks: &'static str,
) -> KvQueue<Failing<'a>, StoppedClock> {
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
    let (kv, clock) = (FakeKv::default(), StoppedClock::default());
    let quick = queue(&kv, &clock, 2);
    sent(&quick, &["a", "b"]);
    // Each read takes twenty seconds: the two messages, the place among them
    // and each of them again as they are looked over, and the place among the
    // marks, so `a` is claimed at two minutes. Its old entry and its mark are
    // read before `b` is claimed, forty seconds later.
    let slow = failing(&kv, &clock, Duration::from_secs(20), "");
    assert_eq!(claimed(&slow), ["a", "b"]);
    let due_at = |one: &str| {
        let held = now(kv.get(&quick.key(HELD, &mail(), &id(one)))).unwrap();
        Row::read(&held.unwrap().value).unwrap().state
    };
    assert_eq!(
        [due_at("a"), due_at("b")],
        [State::Waiting(180_000), State::Waiting(220_000)]
    );
}

#[test]
fn those_claimed_before_the_store_failed_are_handed_over() {
    let (kv, clock) = (FakeKv::default(), StoppedClock::default());
    sent(&queue(&kv, &clock, 2), &["a", "b"]);
    let failing = failing(&kv, &clock, Duration::ZERO, "b");
    assert_eq!(claimed(&failing), ["a"]);
    let failed = now(failing.claim(&mail())).unwrap_err();
    assert_eq!(failed.failed(), FailedKind::Unavailable);
}

#[test]
fn a_verdict_that_could_not_be_tidied_after_is_written_all_the_same() {
    let (kv, clock) = (FakeKv::default(), StoppedClock::default());
    let queue = failing(&kv, &clock, Duration::ZERO, DONE);
    sent(&queue, &["a"]);
    let delivery = now(queue.claim(&mail())).unwrap().remove(0);
    assert_eq!(
        now(queue.settle(&mail(), &delivery.claim(), &Verdict::Done)),
        Ok(true)
    );
    assert_eq!(keys(&kv), ["mail/lunarlight-queue/held/a"]);
    // It keeps no other from being claimed, and is not claimed itself.
    sent(&queue, &["b"]);
    assert_eq!(claimed(&queue), ["b"]);
}

#[test]
fn a_queue_longer_than_a_page_hands_over_the_first_due_of_it() {
    let (kv, clock) = (FakeKv::default(), StoppedClock::default());
    let queue = queue(&kv, &clock, 3);
    let ids: Vec<String> = (0..=PAGE).map(|n| format!("n{n:03}")).collect();
    for one in ids.iter().rev() {
        sent(&queue, &[one]);
        clock.advance(Duration::from_millis(1));
    }
    // The first sent is due first, though its id is the last of them.
    assert_eq!(claimed(&queue), ["n100", "n099", "n098"]);
}

/// Has the notes `ids` sent and their work done.
fn done<K: Kv>(queue: &KvQueue<K, StoppedClock>, ids: &[&str]) {
    sent(queue, ids);
    for delivery in now(queue.claim(&mail())).unwrap() {
        let settled = now(queue.settle(&mail(), &delivery.claim(), &Verdict::Done));
        assert_eq!(settled, Ok(true));
    }
}

/// How many marks of messages that are done `kv` keeps.
fn marks(kv: &FakeKv) -> usize {
    now(kv.keys(&["mail", "lunarlight-queue", DONE].map(str::to_owned)))
        .unwrap()
        .len()
}

#[test]
fn a_queue_that_runs_for_long_keeps_no_more_marks_than_its_bound() {
    let (kv, clock) = (FakeKv::default(), StoppedClock::default());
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
    let (kv, clock) = (FakeKv::default(), StoppedClock::default());
    let queue = queue(&kv, &clock, 2).remembering(HELD_FOR);
    done(&queue, &["a"]);
    clock.advance(HELD_FOR);
    done(&queue, &["b"]);
    let both = [
        "mail/lunarlight-queue/done/a",
        "mail/lunarlight-queue/done/b",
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
            "mail/lunarlight-queue/done/b",
            "mail/lunarlight-queue/done/c"
        ]
    );
}

#[test]
fn a_store_remembers_for_a_day_and_the_memory_for_an_hour() {
    let clock = StoppedClock::default();
    let kept = KvQueue::new(FakeKv::default(), clock.clone(), HELD_FOR).unwrap();
    assert_eq!(kept.remembered, 86_400_000);
    let memory = KvQueue::in_memory(clock, HELD_FOR).unwrap();
    assert_eq!(memory.remembered, 3_600_000);
}

#[test]
fn a_place_that_cannot_be_read_from_is_let_go_of() {
    let other = Cursor::after(&["other".to_owned()], &["other", "a"].map(str::to_owned));
    for place in ["no cursor".to_owned(), other.unwrap().expose()] {
        let (kv, clock) = (FakeKv::default(), StoppedClock::default());
        let queue = queue(&kv, &clock, 2).remembering(HELD_FOR);
        done(&queue, &["a"]);
        clock.advance(HELD_FOR * 2);
        let key = ["mail", "lunarlight-queue", PLACE].map(str::to_owned);
        now(kv.set_if(&key, place.into_bytes(), None)).unwrap();
        done(&queue, &["b"]);
        done(&queue, &["c"]);
        assert_eq!(
            keys(&kv),
            [
                "mail/lunarlight-queue/done/b",
                "mail/lunarlight-queue/done/c"
            ]
        );
    }
}

#[test]
fn those_set_aside_are_listed_by_their_instants_and_then_by_their_ids() {
    let (kv, clock) = (FakeKv::default(), StoppedClock::default());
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
fn aged() -> (FakeKv, StoppedClock) {
    let (kv, clock) = (FakeKv::default(), StoppedClock::default());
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

/// A store in which the messages are gone between the page that lists them and
/// the read of each.
struct Emptied<'a>(&'a FakeKv);

impl Current for Emptied<'_> {}

impl Kv for Emptied<'_> {
    async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
        let held = self.0.get(key).await?;
        Ok(held.filter(|_| !key.iter().any(|part| part == HELD)))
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

    async fn list(&self, prefix: &[String]) -> Result<Vec<lunarlight_store::Pair>, StoreError> {
        self.0.list(prefix).await
    }
}

#[test]
fn a_message_let_go_of_since_it_was_listed_is_passed_over() {
    let (kv, clock) = (FakeKv::default(), StoppedClock::default());
    let queue = KvQueue::new(Emptied(&kv), clock, HELD_FOR).unwrap();
    sent(&queue, &["a", "b"]);
    assert_eq!(claimed(&queue), Vec::<String>::new());
    assert_eq!(entries(&kv), Vec::<String>::new(), "nothing is led to");
}

#[test]
fn marks_are_let_go_of_where_the_place_cannot_be_written() {
    let (kv, clock) = aged();
    let queue = failing(&kv, &clock, Duration::ZERO, PLACE);
    done(&queue.batch(2).remembering(HELD_FOR), &["x"]);
    let left = ["e", "f", "x"].map(|id| format!("mail/lunarlight-queue/done/{id}"));
    assert_eq!(keys(&kv), left);
}

#[test]
fn one_done_longer_ago_than_is_remembered_leaves_no_mark() {
    let (kv, clock) = (FakeKv::default(), StoppedClock::default());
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
    let (kv, clock) = (FakeKv::default(), StoppedClock::default());
    let ids: Vec<String> = (0..150).map(|n| format!("n{n:03}")).collect();
    let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
    let queue = queue(&kv, &clock, 150).remembering(HELD_FOR);
    done(&queue, &ids);
    assert_eq!(marks(&kv), 150);
    clock.advance(HELD_FOR * 2);
    done(&queue, &["z"]);
    assert_eq!(keys(&kv), ["mail/lunarlight-queue/done/z"]);
}

#[test]
fn a_sending_that_fails_has_sent_those_before_it() {
    let clock = StoppedClock::default();
    // The second message fits the store alone, and not beside the first,
    // each counted with what a key costs besides its bytes.
    let queue = KvQueue::new(MemoryKv::holding(4_096), clock, HELD_FOR).unwrap();
    let (mail_queue, long) = (mail_queue(), "x".repeat(3_200));
    let messages = [("a", "a"), ("b", long.as_str())];
    let messages = messages.map(|(one, text)| mail_queue.outgoing(id(one), &note(text)).unwrap());
    let failed = now(queue.send(mail_queue.name(), messages.to_vec())).unwrap_err();
    assert_eq!(failed.reason(), crate::SenderErrorKind::Unavailable);
    assert_eq!(claimed(&queue), ["a"]);
}

#[test]
fn a_message_is_kept_as_the_event_it_was_sent_as() {
    let (kv, clock) = (FakeKv::default(), StoppedClock::default());
    let queue = queue(&kv, &clock, 2);
    sent(&queue, &["a"]);
    let delivery = now(queue.claim(&mail())).unwrap().remove(0);
    assert_eq!(delivery.body(), event("a", r#"{"text":"a","count":1}"#));
}

#[test]
fn an_entry_that_leads_to_no_message_waiting_under_it_is_let_go_of() {
    let (kv, clock) = (FakeKv::default(), StoppedClock::default());
    let queue = queue(&kv, &clock, 5);
    sent(&queue, &["a", "b"]);
    // Left behind: of a claim of `a` before its last, and of a message that is
    // there no longer. And `b` is done, its consumer stopped before the rest.
    for entry in [due("a", -1, 0, -1), due("gone", -1, 0, 0)] {
        put(&kv, &queue.entry(&mail(), &entry), MARK.as_bytes());
    }
    stopped(&kv, &queue, "b");
    assert_eq!(claimed(&queue), ["a"]);
    let claimed_a = listed(&due("a", 60_000, 0, 1));
    assert_eq!(
        keys(&kv),
        [
            "mail/lunarlight-queue/done/b",
            claimed_a.as_str(),
            "mail/lunarlight-queue/held/a"
        ]
    );
}

#[test]
fn a_verdict_moves_its_message_s_entry_to_where_it_is_due_or_lets_go_of_it() {
    let (kv, clock) = (FakeKv::default(), StoppedClock::default());
    let queue = queue(&kv, &clock, 5);
    sent(&queue, &["a", "b", "c", "d"]);
    let verdicts = [
        Verdict::Done,
        Verdict::Again {
            after: Duration::from_secs(30),
        },
        Verdict::Aside(Aside::new(AsideKind::Refused, "no")),
        // Due again where its claim ends, under the entry it has.
        Verdict::Again { after: HELD_FOR },
    ];
    let deliveries = now(queue.claim(&mail())).unwrap();
    for (delivery, verdict) in deliveries.iter().zip(&verdicts) {
        let settled = now(queue.settle(&mail(), &delivery.claim(), verdict));
        assert_eq!(settled, Ok(true), "{verdict:?}");
    }
    assert_eq!(
        entries(&kv),
        [
            listed(&due("b", 30_000, 0, 1)),
            listed(&due("d", 60_000, 0, 1))
        ]
    );
    clock.advance(HELD_FOR);
    assert_eq!(claimed(&queue), ["b", "d"]);
}

#[test]
fn a_queue_is_named_in_the_index_before_its_first_message_is_kept() {
    let (kv, clock) = (FakeKv::default(), StoppedClock::default());
    let queue = queue(&kv, &clock, 2);
    now(queue.send(&mail(), Vec::new())).unwrap();
    assert_eq!(now(kv.keys(&[])).unwrap(), Vec::<Vec<String>>::new());
    // Where the index cannot be written, no message is.
    let unnamed = failing(&kv, &clock, Duration::ZERO, QUEUES);
    assert!(now(mail_queue().send(&unnamed, id("a"), &note("a"))).is_err());
    assert_eq!(now(kv.keys(&[])).unwrap(), Vec::<Vec<String>>::new());
    sent(&queue, &["a"]);
    let entry = ["lunarlight-queue", QUEUES, "mail"].map(str::to_owned);
    let all = now(kv.keys(&[])).unwrap();
    assert_eq!(
        all.iter().map(|key| key.join("/")).collect::<Vec<_>>(),
        [
            "lunarlight-queue/queue_names/mail",
            listed(&due("a", 0, 0, 0)).as_str(),
            "mail/lunarlight-queue/held/a",
        ]
    );
    let named = now(kv.get(&entry)).unwrap().unwrap();
    assert_eq!(named.value, b"lunarlight-queue-1");
    // A queue named there already writes nothing more in the index.
    sent(&unnamed, &["b"]);
    assert_eq!(now(kv.get(&entry)).unwrap(), Some(named));
    assert_eq!(claimed(&queue), ["a", "b"]);
    assert_eq!(now(queue.names()).unwrap(), [mail()]);
}

#[test]
fn every_queue_is_named_from_every_page_of_the_index_and_nothing_else() {
    let (kv, clock) = (FakeKv::default(), StoppedClock::default());
    let queue = queue(&kv, &clock, 2);
    let names: Vec<QueueName> = (0..=PAGE)
        .map(|n| QueueName::new(&format!("q{n:03}")).unwrap())
        .collect();
    for name in &names {
        let message = mail_queue().outgoing(id("a"), &note("a")).unwrap();
        now(queue.send(name, vec![message])).unwrap();
    }
    let index = ["lunarlight-queue", QUEUES];
    let foreign: [&[&str]; 3] = [
        &index,
        &[index[0], index[1], "Mail"],
        &[index[0], index[1], "q", "a"],
    ];
    for foreign in foreign {
        let key: Vec<String> = foreign.iter().copied().map(str::to_owned).collect();
        now(kv.set_if(&key, b"x".to_vec(), None)).unwrap().unwrap();
    }
    assert_eq!(now(queue.names()).unwrap(), names);
}
