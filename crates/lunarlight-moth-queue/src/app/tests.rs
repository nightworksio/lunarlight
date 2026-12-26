use lunarlight_rand::Undrawn;

use super::*;
use crate::Failure;
use crate::consumer::{Delivery, Received};
use crate::name::QueueName;
use crate::sender::Queue;
use crate::testing::{Note, id, mail, now};
use crate::tries::Verdict;

/// A consumer of the queue `name` that does every note.
fn consumer(name: &str) -> Consumer<Note, impl Handler<Note> + Send + 'static, Undrawn> {
    let done = |_: Received<Note>| async { Ok::<(), Failure>(()) };
    Consumer::new(Queue::new(QueueName::new(name).unwrap()), done, Undrawn)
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
    let delivery = Delivery::new(id("n-1"), r#"{"text":"hi","count":1}"#, 1);
    assert_eq!(now(queues.deliver(&mail(), delivery)), Ok(Verdict::Done));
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
fn a_queue_added_twice_is_refused() {
    let app = App::new(()).queue(consumer("mail")).unwrap();
    let doubled = app.queue(consumer("mail")).unwrap_err();
    assert_eq!(doubled.kind(), "doubled");
    assert_eq!(doubled.queue(), &mail());
}
