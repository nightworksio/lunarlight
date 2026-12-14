use std::time::Duration;

use lunarlight_rand::Undrawn;

use super::*;
use crate::consumer::Received;
use crate::sender::Queue;
use crate::testing::{Note, id, mail, note, now};
use crate::tries::Failure;

fn pages() -> QueueName {
    QueueName::new("pages").unwrap()
}

/// The queues `mail`, whose handler does every note, and `pages`, whose
/// handler fails every one and tries it once.
fn queues() -> Queues {
    let done = |_: Received<Note>| async { Ok::<(), Failure>(()) };
    let failing = |_: Received<Note>| async { Err::<(), Failure>(Failure::again("down")) };
    let pages = Queue::new(pages()).tries(Tries::ONCE);
    Queues::new()
        .with(Consumer::new(Queue::new(mail()), done, Undrawn))
        .unwrap()
        .with(Consumer::new(pages, failing, Undrawn))
        .unwrap()
}

fn envelope_of(text: &str) -> String {
    Queue::new(mail())
        .outgoing(id("n-1"), &note(text))
        .envelope()
}

#[test]
fn each_queue_is_delivered_to_its_own_consumer() {
    let queues = queues();
    let delivery = || Delivery::new(id("n-1"), r#"{"text":"hi","count":1}"#, 1);
    assert_eq!(now(queues.deliver(&mail(), delivery())), Ok(Verdict::Done));
    let failed = now(queues.deliver(&pages(), delivery())).unwrap();
    assert_eq!(failed.name(), "aside");
}

#[test]
fn the_names_are_in_order_with_their_tries() {
    let queues = queues();
    let names: Vec<_> = queues.names().map(QueueName::as_str).collect();
    assert_eq!(names, ["mail", "pages"]);
    assert_eq!(queues.tries(&mail()), Some(Tries::STANDARD));
    assert_eq!(queues.tries(&pages()), Some(Tries::ONCE));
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
    let unopened = now(queues.deliver_envelope(&none, &envelope_of("hi"), 1));
    assert_eq!(unopened, Err(Unconsumed::of(&none)));
    assert!(Queues::default().names().next().is_none());
}

#[test]
fn a_second_consumer_of_a_queue_is_refused() {
    let done = |_: Received<Note>| async { Ok::<(), Failure>(()) };
    let doubled = queues()
        .with(Consumer::new(Queue::new(mail()), done, Undrawn))
        .unwrap_err();
    assert_eq!(doubled.queue(), &mail());
    assert_eq!(doubled.kind(), "doubled");
    assert_eq!(doubled.to_string(), "the queue mail has a consumer already");
}

#[test]
fn an_envelope_is_opened_and_delivered() {
    let queues = queues();
    let verdict = now(queues.deliver_envelope(&mail(), &envelope_of("hi"), 1));
    assert_eq!(verdict, Ok(Verdict::Done));
    let tried = now(queues.deliver_envelope(&pages(), &envelope_of("hi"), 1)).unwrap();
    assert_eq!(tried.name(), "aside");
}

#[test]
fn what_is_no_envelope_is_set_aside_as_unreadable() {
    let verdict = now(queues().deliver_envelope(&mail(), "[]", 1)).unwrap();
    assert_eq!(
        verdict,
        Verdict::Aside(Aside::new(AsideKind::Unreadable, "the envelope has no id"))
    );
}

#[test]
fn a_try_again_keeps_the_wait_its_consumer_chose() {
    let failing = |_: Received<Note>| async { Err::<(), Failure>(Failure::again("down")) };
    let queues = Queues::new()
        .with(Consumer::new(Queue::new(mail()), failing, Undrawn))
        .unwrap();
    let verdict = now(queues.deliver_envelope(&mail(), &envelope_of("hi"), 1));
    assert_eq!(
        verdict,
        Ok(Verdict::Again {
            after: Duration::from_secs(30)
        })
    );
}
