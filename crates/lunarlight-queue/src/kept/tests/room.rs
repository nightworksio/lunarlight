//! A store whose largest value is near a message's: what is refused as it is
//! sent, a reason cut to what is left, and a message whose try is not counted;
//! and a store that is out of reach for one write, which refuses nothing.

use lunarlight_testkit::{KvCall, MeddledKv};

use super::super::room::ROOM;
use super::*;
use crate::message::DeadLetter;
use crate::sender::SenderErrorKind;

/// The largest value of the tests' store.
const MOST: usize = 2_000;

/// An instant whose digits are as many as those of every instant near it.
const AT: i64 = 1_000_000_000_000;

/// The note `id` whose event is `length` bytes.
fn of_length(one: &str, length: usize) -> Outgoing {
    let empty = mail_queue().outgoing(id(one), &note("")).unwrap();
    let text = "x".repeat(length.checked_sub(empty.envelope().len()).unwrap());
    mail_queue().outgoing(id(one), &note(&text)).unwrap()
}

/// A store of values of at most [`MOST`] bytes, and a clock at [`AT`].
fn small() -> (FakeKv, StoppedClock) {
    let clock = StoppedClock::default();
    clock.advance(Duration::from_millis(AT.unsigned_abs()));
    (FakeKv::keeping(MOST), clock)
}

/// A message due at `due`, claimed `attempts` times, whose value is exactly
/// [`MOST`] bytes: one sent with no room beside it.
fn full(due: i64, attempts: u32) -> Row {
    let row = Row {
        state: State::Waiting(due),
        attempts,
        claims: AT,
        sent_at: AT,
        body: String::new(),
    };
    let body = "x".repeat(MOST.checked_sub(row.written().len()).unwrap());
    Row { body, ..row }
}

/// Keeps `row` as the message `one`, with its entry.
fn kept(kv: &FakeKv, queue: &KvQueue<&FakeKv, StoppedClock>, one: &str, row: &Row) {
    put(kv, &queue.key(HELD, &mail(), &id(one)), &row.written());
    let entry = Due::of(&id(one), row).unwrap();
    put(kv, &queue.entry(&mail(), &entry), MARK.as_bytes());
}

/// The messages set aside.
fn letters(queue: &KvQueue<&FakeKv, StoppedClock>) -> Vec<DeadLetter> {
    now(queue.aside(&mail(), 10)).unwrap()
}

#[test]
fn the_longest_line_told_of_a_message_leaves_room_for_a_reason() {
    let row = Row {
        state: State::Aside(i64::MIN, Aside::new(AsideKind::Unreadable, "")),
        attempts: u32::MAX,
        claims: i64::MIN,
        sent_at: i64::MIN,
        body: String::new(),
    };
    let reason = "x".repeat(1_000);
    assert_eq!(row.saying(&reason).len() - reason.len(), 109);
}

#[test]
fn a_message_that_leaves_no_room_is_refused_and_none_beside_it_is_sent() {
    let (kv, clock) = small();
    let queue = queue(&kv, &clock, 5);
    let (fits, over) = (of_length("a", MOST - ROOM), of_length("b", MOST - ROOM + 1));
    let refused = now(queue.send(&mail(), vec![fits.clone(), over.clone()])).unwrap_err();
    assert_eq!(refused.reason(), SenderErrorKind::Refused);
    assert!(
        refused.said().contains("larger than the 1488 bytes"),
        "{refused}"
    );
    assert_eq!(keys(&kv), Vec::<String>::new());
    assert_eq!(now(queue.names()), Ok(Vec::new()));
    now(queue.send(&mail(), vec![fits])).unwrap();
    assert_eq!(claimed(&queue), ["a"]);
    // One whose id waits, or is remembered, was sent already.
    kept(&kv, &queue, "b", &full(AT + 1, 1));
    put(&kv, &queue.key(DONE, &mail(), &id("c")), b"x");
    let before = keys(&kv);
    let again = vec![over, of_length("c", MOST)];
    assert_eq!(now(queue.send(&mail(), again)), Ok(()));
    assert_eq!(keys(&kv), before);
}

#[test]
fn a_reason_is_cut_to_what_its_store_has_left() {
    let (kv, clock) = small();
    let queue = queue(&kv, &clock, 5);
    now(queue.send(&mail(), vec![of_length("a", MOST - ROOM)])).unwrap();
    let claim = now(queue.claim(&mail())).unwrap().remove(0).claim();
    let long = Aside::new(AsideKind::Refused, "\u{e9}".repeat(2_048));
    let settled = now(queue.settle(&mail(), &claim, &Verdict::Aside(long)));
    assert_eq!(settled, Ok(true));
    let held = now(kv.get(&queue.key(HELD, &mail(), &id("a")))).unwrap();
    let length = held.unwrap().value.len();
    // The count of the reason's bytes lost a digit, and a character of two
    // bytes is cut whole.
    assert!((MOST - 2..=MOST).contains(&length), "{length}");
    let [letter] = letters(&queue).try_into().unwrap();
    let reason = letter.aside().reason();
    assert!(reason.len() > 300, "{reason}");
    assert!(reason.chars().all(|one| one == '\u{e9}'), "{reason}");
}

#[test]
fn a_message_sent_with_no_room_is_set_aside_with_no_reason() {
    let (kv, clock) = small();
    let queue = queue(&kv, &clock, 5);
    kept(&kv, &queue, "a", &full(AT, 1));
    let claim = Claim::new(id("a"), AT, 1);
    let aside = Verdict::Aside(Aside::new(AsideKind::Refused, "no such page"));
    assert_eq!(now(queue.settle(&mail(), &claim, &aside)), Ok(true));
    let [letter] = letters(&queue).try_into().unwrap();
    assert_eq!(letter.aside().kind(), AsideKind::Refused);
    assert_eq!(letter.aside().reason(), "");
}

/// A store that holds values of at most [`MOST`] bytes, and names no bound.
struct Unnamed<'a>(&'a FakeKv);

impl Current for Unnamed<'_> {}

impl Kv for Unnamed<'_> {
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

    async fn list(&self, prefix: &[String]) -> Result<Vec<lunarlight_store::Pair>, StoreError> {
        self.0.list(prefix).await
    }
}

/// Holds `other`, a queue of batches of `most` over `kv`, to what becomes of a
/// message whose tenth try is a digit more than the store holds.
fn uncounted<K: Kv>(
    kv: &FakeKv,
    clock: &StoppedClock,
    other: &KvQueue<K, StoppedClock>,
    most: u32,
) {
    let queue = queue(kv, clock, most);
    let full = full(AT, 9);
    kept(kv, &queue, "a", &full);
    sent(&queue, &["b"]);
    let mut others = claimed(other);
    others.extend(claimed(other));
    assert_eq!(others, ["b"], "{most}");
    // It is set aside with its body, and no claim comes by it again.
    let [letter] = letters(&queue).try_into().unwrap();
    assert_eq!((letter.id(), letter.attempts()), (&id("a"), 9));
    assert_eq!(letter.body(), Some(full.body.as_str()));
    assert_eq!(letter.aside().kind(), AsideKind::Lapsed);
    assert_eq!(entries(kv).len(), 1, "that of `b`");
    for _ in 0..3 {
        assert_eq!(claimed(other), Vec::<String>::new());
    }
    // Taken up again, its tries are counted from none.
    assert_eq!(now(queue.revive(&mail(), &id("a"))), Ok(true));
    assert_eq!(claimed(other), ["a"]);
}

#[test]
fn a_message_whose_try_cannot_be_counted_is_set_aside_and_stops_no_claim() {
    for most in [1, 5] {
        let (kv, clock) = small();
        uncounted(&kv, &clock, &queue(&kv, &clock, most), most);
        let (kv, clock) = small();
        let unnamed = KvQueue::new(Unnamed(&kv), clock.clone(), HELD_FOR);
        uncounted(&kv, &clock, &unnamed.unwrap().batch(most), most);
    }
}

#[test]
fn a_reason_a_store_that_names_no_bound_refuses_is_left_out() {
    let (kv, clock) = small();
    let queue = queue(&kv, &clock, 5);
    kept(&kv, &queue, "a", &full(AT, 1));
    let unnamed = KvQueue::new(Unnamed(&kv), clock, HELD_FOR).unwrap();
    let aside = Verdict::Aside(Aside::new(AsideKind::Refused, "no such page"));
    let claim = Claim::new(id("a"), AT, 1);
    assert_eq!(now(unnamed.settle(&mail(), &claim, &aside)), Ok(true));
    let [letter] = letters(&queue).try_into().unwrap();
    assert_eq!(letter.aside().kind(), AsideKind::Refused);
    assert_eq!(letter.aside().reason(), "");
}

/// A queue over `kv` whose store answers `error` to the first write of a
/// message, and takes every other.
fn failing_once<'a>(
    kv: &'a FakeKv,
    clock: &StoppedClock,
    error: StoreError,
) -> KvQueue<MeddledKv<'a, &'a FakeKv>, StoppedClock> {
    let writes = AtomicUsize::new(0);
    let store = MeddledKv::over(kv).before(move |_, call, key| {
        let of_it = call == KvCall::SetIf && key.iter().any(|part| part == HELD);
        if of_it && writes.fetch_add(1, Ordering::Relaxed) == 0 {
            return Err(error.clone());
        }
        Ok(())
    });
    KvQueue::new(store, clock.clone(), HELD_FOR).unwrap()
}

#[test]
fn a_store_out_of_reach_as_a_message_is_claimed_sets_none_aside_and_a_later_claim_has_them() {
    let (kv, clock) = small();
    let plain = queue(&kv, &clock, 5);
    sent(&plain, &["a", "b"]);
    let away = StoreError::unavailable("no answer");
    let failing = failing_once(&kv, &clock, away.clone());
    // `b` is not tried for: the store that is out of reach for `a` is for it.
    assert_eq!(now(failing.claim(&mail())).unwrap_err(), away);
    assert_eq!(letters(&plain), [] as [DeadLetter; 0]);
    assert_eq!(entries(&kv).len(), 2);
    // Neither was counted a try it did not have.
    let later = now(failing.claim(&mail())).unwrap();
    let tries = later.iter().map(|one| (one.id().as_str(), one.attempt()));
    assert_eq!(tries.collect::<Vec<_>>(), [("a", 1), ("b", 1)]);
}

#[test]
fn a_store_out_of_reach_as_a_message_is_set_aside_costs_it_no_reason() {
    let (kv, clock) = small();
    let plain = queue(&kv, &clock, 5);
    sent(&plain, &["a"]);
    let claim = now(plain.claim(&mail())).unwrap().remove(0).claim();
    let away = StoreError::unavailable("no answer");
    let failing = failing_once(&kv, &clock, away.clone());
    let aside = Verdict::Aside(Aside::new(AsideKind::Refused, "no such page"));
    assert_eq!(now(failing.settle(&mail(), &claim, &aside)), Err(away));
    assert_eq!(letters(&plain), [] as [DeadLetter; 0]);
    assert_eq!(now(failing.settle(&mail(), &claim, &aside)), Ok(true));
    let [letter] = letters(&plain).try_into().unwrap();
    assert_eq!(letter.aside().reason(), "no such page");
}

#[test]
fn a_reason_says_why_a_message_was_set_aside_where_there_is_room_for_it() {
    let (kv, clock) = small();
    sent(&queue(&kv, &clock, 5), &["a"]);
    // The store refuses the message as it is counted, whatever its length.
    let refusing = failing_once(&kv, &clock, StoreError::refused("not now"));
    assert_eq!(claimed(&refusing), Vec::<String>::new());
    let [letter] = now(refusing.aside(&mail(), 10))
        .unwrap()
        .try_into()
        .unwrap();
    assert_eq!(letter.aside().reason(), UNCOUNTED);
}

/// A queue over `kv` whose store refuses every write of the message `one`.
fn refusing<'a>(
    kv: &'a FakeKv,
    clock: &StoppedClock,
    one: &'static str,
) -> KvQueue<MeddledKv<'a, &'a FakeKv>, StoppedClock> {
    let store = MeddledKv::over(kv).before(move |_, call, key| {
        let of_it = key.iter().any(|part| part == HELD) && key.iter().any(|part| part == one);
        if call == KvCall::SetIf && of_it {
            return Err(StoreError::refused("never"));
        }
        Ok(())
    });
    KvQueue::new(store, clock.clone(), HELD_FOR).unwrap()
}

#[test]
fn a_message_its_store_refuses_to_set_aside_too_holds_up_none_of_its_claim() {
    // The first of the claim, one in its midst and the last of it.
    for (one, others) in [("a", ["b", "c"]), ("b", ["a", "c"]), ("c", ["a", "b"])] {
        let (kv, clock) = small();
        sent(&queue(&kv, &clock, 5), &["a", "b", "c"]);
        assert_eq!(claimed(&refusing(&kv, &clock, one)), others, "{one}");
    }
}

#[test]
fn a_message_its_store_refuses_to_set_aside_too_is_told_of_and_holds_up_no_other() {
    let (kv, clock) = small();
    let plain = queue(&kv, &clock, 5);
    sent(&plain, &["a"]);
    let refusing = refusing(&kv, &clock, "a");
    let refused = now(refusing.claim(&mail())).unwrap_err();
    assert_eq!(refused, StoreError::refused("never"));
    assert_eq!(entries(&kv), Vec::<String>::new());
    sent(&plain, &["b"]);
    assert_eq!(claimed(&refusing), ["b"]);
}
