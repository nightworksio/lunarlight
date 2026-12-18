//! What the unit tests share: a message that holds nothing and the queue
//! it is sent to.

use lunarlight_json::{New, Node};
use lunarlight_moth_queue::{Message, Queue, QueueName, Unfit};

/// A message that holds nothing.
pub(crate) struct Nudge;

impl Message for Nudge {
    fn json<R>(&self, write: impl FnOnce(&New<'_>) -> R) -> R {
        write(&New::Object(vec![]))
    }

    fn read(_: Node<'_>) -> Result<Self, Unfit> {
        Ok(Self)
    }
}

/// The queue the tests send nudges to and consume them from.
pub(crate) fn nudges() -> Queue<Nudge> {
    Queue::new(QueueName::new("nudges").unwrap())
}
