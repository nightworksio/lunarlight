//! A store whose largest value is near a message's: what is refused as it is
//! sent, a reason cut to what is left, and a message no claim can count.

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
    let text = "x".repeat(length - empty.envelope().len());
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
    let body = "x".repeat(MOST - row.written().len());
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

#[test]
fn a_message_whose_try_cannot_be_counted_stops_no_claim_and_is_told_of() {
    for most in [1, 5] {
        let (kv, clock) = small();
        let queue = queue(&kv, &clock, most);
        // Its tenth try is a digit more than the store holds.
        kept(&kv, &queue, "a", &full(AT, 9));
        let refused = now(queue.claim(&mail())).unwrap_err();
        assert_eq!(refused.failed(), FailedKind::Refused);
        assert_eq!(entries(&kv), Vec::<String>::new());
        // It is found again as the queue is looked over, and holds up no other.
        sent(&queue, &["b", "c"]);
        let mut others = Vec::new();
        for _ in 0..4 {
            others.extend(now(queue.claim(&mail())).unwrap_or_default());
        }
        let others: Vec<&str> = others.iter().map(|one| one.id().as_str()).collect();
        assert_eq!(others, ["b", "c"], "{most}");
        let [letter] = letters(&queue).try_into().unwrap();
        assert_eq!((letter.id(), letter.attempts()), (&id("a"), 9));
        assert!(letter.body().is_some());
        assert_eq!(letter.aside().kind(), AsideKind::Unreadable);
        let reason = letter.aside().reason();
        assert!(reason.contains("no room to count another try"), "{reason}");
        // Taken up again, its tries are counted from none.
        assert_eq!(now(queue.revive(&mail(), &id("a"))), Ok(true));
        assert_eq!(letters(&queue), Vec::new());
        assert_eq!(claimed(&queue), ["a"]);
    }
}

#[test]
fn a_message_whose_try_cannot_be_counted_is_let_go_of_by_hand_once_it_is_due() {
    let (kv, clock) = small();
    let queue = queue(&kv, &clock, 5);
    // One a consumer is at work on, and one whose next try is counted still.
    kept(&kv, &queue, "a", &full(AT + 1, 9));
    kept(&kv, &queue, "b", &full(AT, 8));
    for one in ["a", "b"] {
        assert_eq!(now(queue.revive(&mail(), &id(one))), Ok(false), "{one}");
        assert_eq!(now(queue.discard(&mail(), &id(one))), Ok(false), "{one}");
    }
    assert_eq!(letters(&queue), Vec::new());
    clock.advance(Duration::from_millis(1));
    assert_eq!(letters(&queue).len(), 1);
    assert_eq!(now(queue.discard(&mail(), &id("a"))), Ok(true));
    assert_eq!(letters(&queue), Vec::new());
}
