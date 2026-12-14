//! What the unit tests share: a message of their own, a queue's name and
//! an id, and the answer of a future made of fakes.

use std::future::Future;

use lunarlight_json::{New, Node, Step};

use crate::{Message, MessageId, QueueName, Unfit};

/// A note with a count, which is written as an object of a string and a
/// number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Note {
    pub(crate) text: String,
    pub(crate) count: u32,
}

impl Message for Note {
    fn json<R>(&self, write: impl FnOnce(&New<'_>) -> R) -> R {
        let count = self.count.to_string();
        write(&New::Object(vec![
            ("text", New::String(&self.text)),
            ("count", New::Number(&count)),
        ]))
    }

    fn read(node: Node<'_>) -> Result<Self, Unfit> {
        let text = node.get(Step::Key("text")).and_then(|text| text.as_str());
        let text = text.ok_or_else(|| Unfit::new("it has no text"))?;
        let count = node.get(Step::Key("count")).map(|count| count.raw());
        let count = count.and_then(|count| count.parse().ok());
        let count = count.ok_or_else(|| Unfit::new("it has no count"))?;
        Ok(Self {
            text: text.to_owned(),
            count,
        })
    }
}

/// The note `text`, counted once.
pub(crate) fn note(text: &str) -> Note {
    Note {
        text: text.to_owned(),
        count: 1,
    }
}

/// The queue the tests send to.
pub(crate) fn mail() -> QueueName {
    QueueName::new("mail").unwrap()
}

/// The id `text`.
pub(crate) fn id(text: &str) -> MessageId {
    MessageId::new(text).unwrap()
}

/// What `future`, made of fakes, answers when it is polled once.
pub(crate) fn now<F: Future>(future: F) -> F::Output {
    lunarlight_testkit::answered(future).unwrap()
}
