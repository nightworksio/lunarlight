use std::time::Duration;

use lunarlight_rand::Undrawn;

use super::*;
use crate::consumer::Received;
use crate::sender::Queue;
use crate::testing::{Note, event, id, mail, mail_queue, notes, now};
use crate::{STANDARD_TRIES, WorkError};

fn pages() -> QueueName {
    QueueName::new("pages").unwrap()
}

/// The queues `mail`, whose handler does every note, and `pages`, whose
/// handler fails every one and tries it once.
fn queues() -> Queues {
    let done = |_: Received<Note>| async { Ok::<(), WorkError>(()) };
    let failing = |_: Received<Note>| async { Err::<(), WorkError>(WorkError::again("down")) };
    let pages = Queue::new(pages(), notes()).tries(STANDARD_TRIES.once());
    Queues::new()
        .with(Consumer::new(mail_queue(), done, Undrawn))
        .unwrap()
        .with(Consumer::new(pages, failing, Undrawn))
        .unwrap()
}

const HI: &str = r#"{"text":"hi","count":1}"#;

#[test]
fn each_queue_is_delivered_to_its_own_consumer() {
    let queues = queues();
    let delivery = || Delivery::new(id("n-1"), event("n-1", HI), 1);
    assert_eq!(now(queues.deliver(&mail(), delivery())), Ok(Verdict::Done));
    let failed = now(queues.deliver(&pages(), delivery())).unwrap();
    assert_eq!(failed.name(), "aside");
}

#[test]
fn the_names_are_in_order_with_their_tries() {
    let queues = queues();
    let names: Vec<_> = queues.names().map(QueueName::as_str).collect();
    assert_eq!(names, ["mail", "pages"]);
    assert_eq!(queues.tries(&mail()), Some(STANDARD_TRIES));
    assert_eq!(queues.tries(&pages()), Some(STANDARD_TRIES.once()));
    assert_eq!(queues.tries(&QueueName::new("none").unwrap()), None);
    assert_eq!(
        format!("{queues:?}"),
        r#"[QueueName("mail"), QueueName("pages")]"#
    );
}

#[test]
fn a_queue_with_no_consumer_is_the_hosts_to_hand_back() {
    let queues = queues();
    let none = QueueName::new("none").unwrap();
    let delivery = Delivery::new(id("n-1"), "{}", 1);
    let unconsumed = now(queues.deliver(&none, delivery)).unwrap_err();
    assert_eq!(unconsumed.queue(), &none);
    assert_eq!(unconsumed.kind(), "unconsumed");
    assert_eq!(
        unconsumed.to_string(),
        "the queue none has no consumer here"
    );
    assert_eq!(
        lunarlight_said::Says::said(&unconsumed).json(),
        r#"{"id":"queue.unconsumed","arguments":{"queue":"none"}}"#
    );
    for body in [event("n-1", HI).as_str(), "no event"] {
        assert_eq!(queues.open(&none, body, 1), Err(Unconsumed::of(&none)));
    }
    assert!(Queues::default().names().next().is_none());
}

#[test]
fn a_second_consumer_of_a_queue_is_refused() {
    let done = |_: Received<Note>| async { Ok::<(), WorkError>(()) };
    let doubled = queues()
        .with(Consumer::new(mail_queue(), done, Undrawn))
        .unwrap_err();
    assert_eq!(doubled.queue(), &mail());
    assert_eq!(doubled.kind(), "doubled");
    assert_eq!(doubled.to_string(), "the queue mail has a consumer already");
    assert_eq!(
        lunarlight_said::Says::said(&doubled).json(),
        r#"{"id":"queue.doubled","arguments":{"queue":"mail"}}"#
    );
}

#[test]
fn the_consumers_of_two_are_joined_where_no_queue_is_in_both() {
    let done = |_: Received<Note>| async { Ok::<(), WorkError>(()) };
    let of = |name: &str| {
        let queue = Queue::new(QueueName::new(name).unwrap(), notes());
        Queues::new()
            .with(Consumer::new(queue, done, Undrawn))
            .unwrap()
    };
    let joined = queues().and(of("post")).unwrap();
    let names: Vec<_> = joined.names().map(QueueName::as_str).collect();
    assert_eq!(names, ["mail", "pages", "post"]);
    let doubled = queues().and(of("pages")).unwrap_err();
    assert_eq!(doubled.queue(), &pages());
}

#[test]
fn a_body_is_opened_and_delivered() {
    let queues = queues();
    let body = event("n-1", HI);
    let delivery = queues.open(&mail(), &body, 3).unwrap().unwrap();
    assert_eq!(delivery, Delivery::new(id("n-1"), body, 3));
    assert_eq!(now(queues.deliver(&mail(), delivery)), Ok(Verdict::Done));
}

#[test]
fn an_event_of_another_source_is_known_by_its_source_and_its_id() {
    let queues = queues();
    let known = |body: &str| {
        let delivery = queues.open(&mail(), body, 1).unwrap().unwrap();
        delivery.id().to_string()
    };
    let ours = event("1", HI);
    assert_eq!(known(&ours), "1");
    let theirs = ours.replace("/notes", "/orders");
    // The SHA-256 of `/orders`, a line feed and `1`.
    assert_eq!(
        known(&theirs),
        "1d00f60a0688bc3f9ab2656a89c99d9a32290c3cdd833ad4363d13f8b249f7d5"
    );
    assert_ne!(known(&theirs), known(&ours.replace("/notes", "/bills")));
    // An id no message may have is known the same way, whoever wrote it.
    let spaced = event("a b", HI);
    assert_eq!(
        known(&spaced),
        "b72ee4937446ff0a53e7327c42b9bd0a4e9b4e8af5355c605d281a82ab146f8f"
    );
}

#[test]
fn what_is_no_event_is_set_aside_as_unreadable() {
    assert_eq!(
        queues().open(&mail(), "[]", 1).unwrap(),
        Err(Aside::new(
            AsideKind::Unreadable,
            "the document is no JSON object"
        ))
    );
}

#[test]
fn a_try_again_keeps_the_wait_its_consumer_chose() {
    let failing = |_: Received<Note>| async { Err::<(), WorkError>(WorkError::again("down")) };
    let queues = Queues::new()
        .with(Consumer::new(mail_queue(), failing, Undrawn))
        .unwrap();
    let delivery = Delivery::new(id("n-1"), event("n-1", HI), 1);
    assert_eq!(
        now(queues.deliver(&mail(), delivery)),
        Ok(Verdict::Again {
            after: Duration::from_secs(30)
        })
    );
}
