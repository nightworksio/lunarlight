use std::sync::Arc;
use std::time::Duration;

use lunarlight_json::{New, Node};
use lunarlight_queue::{
    Delivery, Envelope, MessageId, Queue, QueueName, Received, STANDARD_TRIES, SqlQueue, Unfit,
    Verdict, WorkError,
};
use lunarlight_rand::Undrawn;
use lunarlight_store::Dialect;
use lunarlight_testkit::{ScriptedSql, StoppedClock, answered};

use super::*;

/// A message that says nothing, written as `null`.
struct Nudge;

impl Message for Nudge {
    fn json<R>(&self, write: impl FnOnce(&New<'_>) -> R) -> R {
        write(&New::Null)
    }

    fn read(_: Node<'_>) -> Result<Self, Unfit> {
        Ok(Self)
    }
}

/// The name of the queue `mail`.
fn mail() -> QueueName {
    QueueName::new("mail").unwrap()
}

/// The queue `name` of nudges.
fn queue(name: &str) -> Queue<Nudge> {
    let envelope = Envelope::new("/nudges", "example.nudge.sent").unwrap();
    Queue::new(QueueName::new(name).unwrap(), envelope)
}

/// A consumer of the queue `name` that does every message.
fn consumer(name: &str) -> Consumer<Nudge, impl Handler<Nudge> + Send + 'static, Undrawn> {
    let done = |_: Received<Nudge>| async { Ok::<(), WorkError>(()) };
    Consumer::new(queue(name), done, Undrawn)
}

#[test]
fn an_application_with_no_queue_has_no_consumers() {
    assert!(App::new(()).queues().is_none());
}

#[test]
fn each_queue_added_is_consumed_and_a_host_delivers_to_it() {
    let app = App::new(())
        .queue(consumer("mail"))
        .unwrap()
        .queue(consumer("pages"))
        .unwrap();
    let part = app.feature::<Consumers>().unwrap();
    assert_eq!(part.work(), Some("the consumers of its queues"));
    let queues = app.queues().unwrap();
    let names: Vec<&str> = queues.names().map(QueueName::as_str).collect();
    assert_eq!(names, ["mail", "pages"]);
    let id = MessageId::new("n-1").unwrap();
    let sent = queue("mail").outgoing(id.clone(), &Nudge).unwrap();
    let delivery = Delivery::new(id, sent.envelope(), 1);
    assert_eq!(
        answered(queues.deliver(&mail(), delivery)).unwrap(),
        Ok(Verdict::Done)
    );
}

#[test]
fn a_host_that_owns_the_consumers_takes_them_out() {
    let mut app = App::new(()).queue(consumer("mail")).unwrap();
    let queues = app.take_queues().unwrap();
    assert_eq!(queues.names().collect::<Vec<_>>(), [&mail()]);
    assert!(app.queues().is_none());
    assert!(app.take_queues().is_none());
}

#[test]
fn each_receiver_of_an_event_is_consumed_beside_the_queues() {
    let done = |_: Received<Nudge>| async { Ok::<(), WorkError>(()) };
    let receiving = |name: &str| {
        let envelope = Envelope::new("/nudges", "example.nudge.sent").unwrap();
        let name = QueueName::new(name).unwrap();
        Receivers::<Nudge>::new(envelope)
            .with(name, STANDARD_TRIES, done, Undrawn)
            .unwrap()
    };
    let app = App::new(())
        .queue(consumer("mail"))
        .unwrap()
        .receivers(receiving("counting"))
        .unwrap();
    let names: Vec<&str> = app
        .queues()
        .unwrap()
        .names()
        .map(QueueName::as_str)
        .collect();
    assert_eq!(names, ["counting", "mail"]);
    let doubled = app.receivers(receiving("mail")).unwrap_err();
    assert_eq!(doubled.queue(), &mail());
}

#[test]
fn a_queue_added_twice_is_refused() {
    let app = App::new(()).queue(consumer("mail")).unwrap();
    let doubled = app.queue(consumer("mail")).unwrap_err();
    assert_eq!(doubled.kind(), "doubled");
    assert_eq!(doubled.queue().as_str(), "mail");
}

#[test]
fn an_application_says_where_its_messages_set_aside_are_and_no_host_runs_them() {
    let app = App::new(());
    assert!(app.letters().is_none());
    let sql = Arc::new(ScriptedSql::new(Dialect::Sqlite));
    let table = SqlQueue::new(
        Arc::clone(&sql),
        StoppedClock::default(),
        Duration::from_mins(1),
    )
    .unwrap();
    let app = app.keep_letters(Letters::new().queue(Arc::new(table), [mail()]));
    let shelves = app.letters().unwrap().shelves();
    assert_eq!(shelves.len(), 1);
    assert_eq!(shelves[0].queues(), [mail()]);
    assert_eq!(app.feature::<SetAside>().unwrap().work(), None);
    sql.finish().unwrap();
}

#[test]
fn an_application_over_a_queue_that_does_not_last_does_not_start() {
    let clock = lunarlight_testkit::StoppedClock::default();
    let minute = std::time::Duration::from_secs(60);
    let start = |app: App<()>| {
        let started = app.start(lunarlight_moth::Runs::nothing());
        lunarlight_testkit::answered(started).unwrap()
    };
    let lasting = lunarlight_testkit::FakeBacklog::new(&clock, minute).unwrap();
    assert!(start(App::new(()).over_lasting(&lasting)).is_ok());
    let memory = lunarlight_queue::KvQueue::in_memory(clock, minute).unwrap();
    let refused = start(App::new(()).over_lasting(&memory)).unwrap_err();
    assert_eq!(refused.kind(), "failed");
    assert!(
        refused.to_string().contains("the queue's store"),
        "{refused}"
    );
    let why = std::error::Error::source(&refused).map(ToString::to_string);
    let forgets =
        "the queue is kept in a process's memory, and another event may reach another process";
    assert_eq!(why.as_deref(), Some(forgets));
}
