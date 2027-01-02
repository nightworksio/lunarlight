use std::sync::Mutex;
use std::time::Duration;

use lunarlight_rand::Undrawn;
use lunarlight_testkit::FakeRandom;

use super::*;
use crate::Tries;
use crate::sender::Queue;
use crate::testing::{Note, event, id, mail, mail_queue, note, now};
use crate::tries::STANDARD_TRIES;

fn delivery(attempt: u32) -> Delivery {
    let body = event("n-1", r#"{"text":"hi","count":2}"#);
    Delivery::new(id("n-1"), body, attempt)
}

/// What a handler was handed: the message's id, its try and its text.
type Seen = Mutex<Vec<(MessageId, u32, String)>>;

#[test]
fn a_message_read_back_reaches_its_handler_with_its_id_and_try() {
    let seen = Seen::default();
    let handler = |received: Received<Note>| {
        let (id, attempt) = (received.id().clone(), received.attempt());
        assert_eq!(received.message().count, 2);
        assert_eq!(received.event().event_type(), "example.note.sent");
        assert_eq!(received.trace(), None);
        let text = received.into_message().text;
        seen.lock().unwrap().push((id, attempt, text));
        async { Ok::<(), WorkError>(()) }
    };
    let consumer = Consumer::new(mail_queue(), handler, Undrawn);
    assert_eq!(now(consumer.deliver(delivery(2))), Verdict::Done);
    assert_eq!(*seen.lock().unwrap(), [(id("n-1"), 2, "hi".to_owned())]);
    assert_eq!(consumer.queue().name(), &mail());
}

#[test]
fn a_failure_is_decided_by_the_queues_tries() {
    let handler = |_: Received<Note>| async { Err::<(), WorkError>(WorkError::again("down")) };
    let consumer = Consumer::new(mail_queue(), handler, Undrawn);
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
    let handler = |_: Received<Note>| async { Err::<(), WorkError>(WorkError::again("down")) };
    let consumer = Consumer::new(mail_queue(), handler, FakeRandom::of([0, 0]));
    assert_eq!(
        now(consumer.deliver(delivery(1))),
        Verdict::Again {
            after: Duration::from_secs(15)
        }
    );
}

#[test]
fn a_message_that_cannot_be_read_is_set_aside_and_reaches_no_handler() {
    let handler = |_: Received<Note>| -> std::future::Ready<Result<(), WorkError>> {
        panic!("a handler was handed what it cannot read")
    };
    let consumer = Consumer::new(mail_queue(), handler, Undrawn);
    let aside = |body: &str| {
        let verdict = now(consumer.deliver(Delivery::new(id("n-1"), body, 1)));
        let Verdict::Aside(aside) = verdict else {
            panic!("not set aside: {verdict:?}");
        };
        aside
    };
    let unfit = aside(&event("n-1", r#"{"count":2}"#));
    assert_eq!(unfit.kind(), AsideKind::Unreadable);
    assert!(unfit.reason().ends_with("it has no text"), "{unfit}");
    let bare = aside(r#"{"text":"hi","count":2}"#);
    assert_eq!(bare.kind(), AsideKind::Unreadable);
    assert_eq!(
        bare.reason(),
        "specversion: a required attribute is missing"
    );
}

#[test]
fn an_event_of_a_type_its_queue_does_not_take_is_tried_again_and_then_set_aside_as_unknown() {
    let sent = |named: &str, attempt: u32| {
        let body = event("n-1", r#"{"text":"hi","count":1}"#).replace("example.note.sent", named);
        Delivery::new(id("n-1"), body, attempt)
    };
    let done = |_: Received<Note>| async { Ok::<(), WorkError>(()) };
    let consumer = Consumer::new(mail_queue(), done, Undrawn);
    for (attempt, wait) in [(1, 30), (4, 240)] {
        assert_eq!(
            now(consumer.deliver(sent("example.note.read", attempt))),
            Verdict::Again {
                after: Duration::from_secs(wait)
            }
        );
    }
    assert_eq!(
        now(consumer.deliver(sent("example.note.read", 5))),
        Verdict::Aside(Aside::new(
            AsideKind::Unknown,
            "its queue takes no event of the type example.note.read"
        ))
    );
    let long = now(consumer.deliver(sent(&"t".repeat(129), 5)));
    let Verdict::Aside(aside) = long else {
        panic!("not set aside: {long:?}");
    };
    let (start, named) = aside.reason().rsplit_once(' ').unwrap();
    assert_eq!(start, "its queue takes no event of the type");
    assert_eq!(named, "t".repeat(128));

    let once = Consumer::new(mail_queue().tries(STANDARD_TRIES.once()), done, Undrawn);
    let Verdict::Aside(aside) = now(once.deliver(sent("example.note.read", 1))) else {
        panic!("a queue that tries once tried again");
    };
    assert_eq!(aside.kind(), AsideKind::Unknown);

    let both = Queue::new(mail(), crate::testing::notes().also("example.note.read"));
    let consumer = Consumer::new(both, done, Undrawn);
    assert_eq!(
        now(consumer.deliver(sent("example.note.read", 1))),
        Verdict::Done
    );
}

#[test]
fn the_span_a_message_was_sent_from_reaches_its_handler() {
    let parent = "00-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-01";
    let context = SpanContext::received([("traceparent", parent)]).unwrap();
    let sent = mail_queue()
        .outgoing(id("n-1"), &note("hi"))
        .unwrap()
        .traced(Some(&context));
    let carried = Mutex::new(None);
    let handler = |received: Received<Note>| {
        *carried.lock().unwrap() = received.trace();
        async { Ok::<(), WorkError>(()) }
    };
    let consumer = Consumer::new(mail_queue(), handler, Undrawn);
    let delivery = Delivery::new(id("n-1"), sent.envelope(), 1);
    assert_eq!(now(consumer.deliver(delivery)), Verdict::Done);
    assert_eq!(*carried.lock().unwrap(), Some(context));
}

#[test]
fn a_try_past_the_last_is_set_aside_unhandled() {
    let handler = |_: Received<Note>| -> std::future::Ready<Result<(), WorkError>> {
        panic!("a try past the last was handled")
    };
    let queue = mail_queue().tries(Tries {
        attempts: 3,
        ..STANDARD_TRIES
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
    let handler = |_: Received<Note>| async { Ok::<(), WorkError>(()) };
    let queue = mail_queue().tries(STANDARD_TRIES.once());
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
    let body = event("n-1", r#"{"text":"hi","count":2}"#);
    assert_eq!(delivery(7).body(), body);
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
        event: opened(&event("n-1", "\"hunter2\"")).unwrap(),
        message: note("hunter2"),
    };
    let shown = format!("{received:?}");
    assert!(!shown.contains("hunter2"), "{shown}");
    assert!(shown.contains("n-1"), "{shown}");
    let consumer = Consumer::new(
        mail_queue(),
        |_: Received<Note>| async { Ok::<(), WorkError>(()) },
        Undrawn,
    );
    assert!(format!("{consumer:?}").contains("mail"));
    let handling = Handling::new(async { Err(WorkError::never("hunter2")) });
    assert_eq!(format!("{handling:?}"), "Handling { .. }");
}
