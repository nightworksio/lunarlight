use std::sync::{Arc, Mutex};
use std::time::Duration;

use lunarlight_rand::Undrawn;
use lunarlight_store::Dialect;
use lunarlight_testkit::{ScriptedSql, StoppedClock};

use super::*;
use crate::consumer::{Delivery, Received};
use crate::testing::{Kept, Note, id, mail_queue, note, notes, now};
use crate::{STANDARD_TRIES, Verdict, WorkError};

fn named(text: &str) -> QueueName {
    QueueName::new(text).unwrap()
}

/// The receivers `mailing`, which does each note and keeps its text in
/// `done`, and `counting`, which fails each and tries it once.
fn receivers(done: &Arc<Mutex<Vec<String>>>) -> Receivers<Note> {
    let done = Arc::clone(done);
    let does = move |received: Received<Note>| {
        done.lock().unwrap().push(received.into_message().text);
        async { Ok::<(), WorkError>(()) }
    };
    let fails = |_: Received<Note>| async { Err::<(), WorkError>(WorkError::again("down")) };
    Receivers::new(notes())
        .with(named("mailing"), STANDARD_TRIES, does, Undrawn)
        .unwrap()
        .with(named("counting"), STANDARD_TRIES.once(), fails, Undrawn)
        .unwrap()
}

#[test]
fn an_event_is_sent_to_the_queue_of_each_receiver_in_the_order_they_are_listed() {
    let topic = receivers(&Arc::default()).topic();
    assert_eq!(topic.receivers(), [named("mailing"), named("counting")]);
    let event = topic.outgoing(id("n-1"), &note("hi")).unwrap();
    assert_eq!(
        event,
        mail_queue().outgoing(id("n-1"), &note("hi")).unwrap()
    );
    let sender = Kept::default();
    now(topic.send(&sender, &event)).unwrap();
    let to_each = [
        (named("mailing"), event.clone()),
        (named("counting"), event),
    ];
    assert_eq!(sender.sent(), to_each);
}

#[test]
fn a_queue_that_fails_keeps_the_event_from_no_other() {
    let topic = receivers(&Arc::default()).topic();
    let event = topic.outgoing(id("n-1"), &note("hi")).unwrap();
    let sender = Kept::failing([SenderError::unavailable("no answer")]);
    let failed = now(topic.send(&sender, &event));
    assert_eq!(failed, Err(SenderError::unavailable("no answer")));
    assert_eq!(sender.sent(), [(named("counting"), event.clone())]);
    // The first failure is the one that is told.
    let sender = Kept::failing([
        SenderError::unavailable("no answer"),
        SenderError::refused("too large"),
    ]);
    let failed = now(topic.send(&sender, &event));
    assert_eq!(failed, Err(SenderError::unavailable("no answer")));
}

#[test]
fn each_receiver_is_handed_the_event_and_decides_of_its_own() {
    let done = Arc::default();
    let receivers = receivers(&done);
    let event = receivers.topic().outgoing(id("n-1"), &note("hi")).unwrap();
    let queues = receivers.into_queues();
    let delivered = |queue: &str| {
        let delivery = Delivery::new(id("n-1"), event.envelope(), 1);
        now(queues.deliver(&named(queue), delivery)).unwrap()
    };
    assert_eq!(delivered("counting").name(), "aside");
    assert_eq!(delivered("mailing"), Verdict::Done);
    assert_eq!(*done.lock().unwrap(), ["hi"]);
    assert_eq!(
        queues.tries(&named("counting")),
        Some(STANDARD_TRIES.once())
    );
}

#[test]
fn a_receiver_listed_twice_is_refused() {
    let does = |_: Received<Note>| async { Ok::<(), WorkError>(()) };
    let doubled = receivers(&Arc::default())
        .with(named("mailing"), STANDARD_TRIES, does, Undrawn)
        .unwrap_err();
    assert_eq!(doubled.queue(), &named("mailing"));
}

#[test]
fn a_receiver_listed_later_is_no_part_of_a_topic_made_before() {
    let none = Receivers::<Note>::new(notes());
    let before = none.topic();
    let does = |_: Received<Note>| async { Ok::<(), WorkError>(()) };
    let one = none
        .with(named("mailing"), STANDARD_TRIES, does, Undrawn)
        .unwrap();
    assert_eq!(before.receivers(), [] as [QueueName; 0]);
    assert_eq!(one.topic().receivers(), [named("mailing")]);
}

#[test]
fn an_event_is_a_statement_for_each_receiver_in_the_table_and_in_the_outbox() {
    let sql = ScriptedSql::new(Dialect::Sqlite);
    let minute = Duration::from_mins(1);
    let table = SqlQueue::new(&sql, StoppedClock::default(), minute).unwrap();
    let outbox = Outbox::new(&sql, StoppedClock::default(), minute).unwrap();
    let topic = receivers(&Arc::default()).topic();
    let event = topic.outgoing(id("n-1"), &note("hi")).unwrap();
    let queues = [named("mailing"), named("counting")];
    let of_table = queues.each_ref().map(|name| table.statement(name, &event));
    assert_eq!(topic.sent(&table, &event), of_table);
    let of_outbox = queues.map(|name| outbox.statement(&name, "order-7", &event));
    assert_eq!(topic.written(&outbox, "order-7", &event), of_outbox);
    sql.finish().unwrap();
}

#[test]
fn receivers_show_the_event_and_their_names() {
    let receivers = receivers(&Arc::default());
    let shown = format!("{receivers:?}");
    for said in ["example.note.sent", "mailing", "counting"] {
        assert!(shown.contains(said), "{shown}");
    }
    assert!(shown.contains(&format!("{:?}", receivers.topic())));
}
