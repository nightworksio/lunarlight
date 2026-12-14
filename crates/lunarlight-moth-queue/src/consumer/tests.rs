use std::sync::Mutex;
use std::time::Duration;

use lunarlight_rand::Undrawn;
use lunarlight_testkit::FakeRandom;

use super::*;
use crate::sender::Queue;
use crate::testing::{Note, id, mail, note, now};

fn delivery(attempt: u32) -> Delivery {
    Delivery::new(id("n-1"), r#"{"text":"hi","count":2}"#, attempt)
}

/// What a handler was handed: the message's id, its try and its text.
type Seen = Mutex<Vec<(MessageId, u32, String)>>;

#[test]
fn a_message_read_back_reaches_its_handler_with_its_id_and_try() {
    let seen = Seen::default();
    let handler = |received: Received<Note>| {
        let (id, attempt) = (received.id().clone(), received.attempt());
        assert_eq!(received.message().count, 2);
        let text = received.into_message().text;
        seen.lock().unwrap().push((id, attempt, text));
        async { Ok::<(), Failure>(()) }
    };
    let consumer = Consumer::new(Queue::new(mail()), handler, Undrawn);
    assert_eq!(now(consumer.deliver(delivery(2))), Verdict::Done);
    assert_eq!(*seen.lock().unwrap(), [(id("n-1"), 2, "hi".to_owned())]);
    assert_eq!(consumer.queue().name(), &mail());
}

#[test]
fn a_failure_is_decided_by_the_queues_tries() {
    let handler = |_: Received<Note>| async { Err::<(), Failure>(Failure::again("down")) };
    let consumer = Consumer::new(Queue::new(mail()), handler, Undrawn);
    assert_eq!(
        now(consumer.deliver(delivery(1))),
        Verdict::Again {
            after: Duration::from_secs(30)
        }
    );
    let last = now(consumer.deliver(delivery(5)));
    assert_eq!(
        last,
        Verdict::Aside(Aside::new(
            AsideKind::Spent,
            "its last try, 5 of 5, failed: down"
        ))
    );
}

#[test]
fn a_wait_the_consumer_chose_is_moved_by_a_draw_from_its_source() {
    let handler = |_: Received<Note>| async { Err::<(), Failure>(Failure::again("down")) };
    let consumer = Consumer::new(Queue::new(mail()), handler, FakeRandom::of([0, 0]));
    assert_eq!(
        now(consumer.deliver(delivery(1))),
        Verdict::Again {
            after: Duration::from_secs(15)
        }
    );
}

#[test]
fn a_message_that_cannot_be_read_is_set_aside_and_reaches_no_handler() {
    let handler = |_: Received<Note>| -> std::future::Ready<Result<(), Failure>> {
        panic!("a handler was handed what it cannot read")
    };
    let consumer = Consumer::new(Queue::new(mail()), handler, Undrawn);
    let unread = Delivery::new(id("n-1"), r#"{"count":2}"#, 1);
    let verdict = now(consumer.deliver(unread));
    let Verdict::Aside(aside) = verdict else {
        panic!("not set aside: {verdict:?}");
    };
    assert_eq!(aside.kind(), AsideKind::Unreadable);
    assert!(aside.reason().ends_with("it has no text"), "{aside}");
}

#[test]
fn a_try_past_the_last_is_set_aside_unhandled() {
    let handler = |_: Received<Note>| -> std::future::Ready<Result<(), Failure>> {
        panic!("a try past the last was handled")
    };
    let queue = Queue::new(mail()).tries(Tries {
        attempts: 3,
        ..Tries::STANDARD
    });
    let consumer = Consumer::new(queue, handler, Undrawn);
    assert_eq!(
        now(consumer.deliver(delivery(4))),
        Verdict::Aside(Aside::new(
            AsideKind::Lapsed,
            "its last try, 3 of 3, stopped without an answer"
        ))
    );
}

#[test]
fn the_last_try_is_handled() {
    let handler = |_: Received<Note>| async { Ok::<(), Failure>(()) };
    let queue = Queue::new(mail()).tries(Tries::ONCE);
    let consumer = Consumer::new(queue, handler, Undrawn);
    assert_eq!(now(consumer.deliver(delivery(1))), Verdict::Done);
    assert_eq!(now(consumer.deliver(delivery(0))), Verdict::Done);
}

#[test]
fn a_delivery_counts_its_tries_from_one() {
    assert_eq!(delivery(0).attempt(), 1);
    assert_eq!(delivery(1).attempt(), 1);
    assert_eq!(delivery(7).attempt(), 7);
    assert_eq!(delivery(7).id(), &id("n-1"));
    assert_eq!(delivery(7).json(), r#"{"text":"hi","count":2}"#);
}

#[test]
fn a_delivery_opens_from_an_envelope() {
    let outgoing = Queue::new(mail()).outgoing(id("n-1"), &note("hi"));
    let opened = Delivery::from_envelope(&outgoing.envelope(), 3).unwrap();
    assert_eq!(opened, Delivery::new(id("n-1"), outgoing.json(), 3));
    let refused = Delivery::from_envelope("{}", 1).unwrap_err();
    assert_eq!(refused.reason(), "the envelope has no id");
}

#[test]
fn a_delivery_and_a_received_message_show_no_message() {
    let secret = Delivery::new(id("n-1"), r#"{"text":"hunter2","count":1}"#, 1);
    let shown = format!("{secret:?}");
    assert!(!shown.contains("hunter2"), "{shown}");
    assert!(shown.contains("28 bytes"), "{shown}");
    let received = Received {
        id: id("n-1"),
        attempt: 1,
        message: note("hunter2"),
    };
    let shown = format!("{received:?}");
    assert!(!shown.contains("hunter2"), "{shown}");
    assert!(shown.contains("n-1"), "{shown}");
    let consumer = Consumer::new(
        Queue::<Note>::new(mail()),
        |_: Received<Note>| async { Ok::<(), Failure>(()) },
        Undrawn,
    );
    assert!(format!("{consumer:?}").contains("mail"));
    let handling = Handling::new(async { Err(Failure::never("hunter2")) });
    assert_eq!(format!("{handling:?}"), "Handling { .. }");
}
