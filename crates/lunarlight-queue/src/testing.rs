//! What the unit tests share: a message of their own, a queue's name and
//! an id, and the answer of a future made of fakes.

use std::collections::VecDeque;
use std::future::Future;
use std::sync::Mutex;

use lunarlight_json::{New, Node, Step};

use crate::{Envelope, Message, MessageId, Outgoing, Queue, QueueName, Sender, SenderError, Unfit};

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

/// Where the tests' notes are from, and what they are.
pub(crate) const SOURCE: &str = "/notes";
pub(crate) const TYPE: &str = "example.note.sent";

/// What the notes say of themselves as events.
pub(crate) fn notes() -> Envelope {
    Envelope::new(SOURCE, TYPE).unwrap()
}

/// The queue of notes the tests send to.
pub(crate) fn mail_queue() -> Queue<Note> {
    Queue::new(mail(), notes())
}

/// The event `id` of the notes, whose data is `data`.
pub(crate) fn event(id: &str, data: &str) -> String {
    format!(
        r#"{{"specversion":"1.0","id":"{id}","source":"{SOURCE}","type":"{TYPE}","data":{data}}}"#
    )
}

/// The id `text`.
pub(crate) fn id(text: &str) -> MessageId {
    MessageId::new(text).unwrap()
}

/// A sender that fails with each error it was made with in turn, and then
/// keeps each message it is sent with its queue. It stands in for the
/// testkit's own, which is a sender of the crate as a program takes it and
/// not as its unit tests are built.
#[derive(Default)]
pub(crate) struct Kept {
    fails: Mutex<VecDeque<SenderError>>,
    sent: Mutex<Vec<(QueueName, Outgoing)>>,
}

impl Kept {
    pub(crate) fn failing(fails: impl IntoIterator<Item = SenderError>) -> Self {
        Self {
            fails: Mutex::new(fails.into_iter().collect()),
            sent: Mutex::default(),
        }
    }

    pub(crate) fn sent(&self) -> Vec<(QueueName, Outgoing)> {
        self.sent.lock().unwrap().clone()
    }
}

impl Sender for Kept {
    fn send(
        &self,
        queue: &QueueName,
        messages: Vec<Outgoing>,
    ) -> impl Future<Output = Result<(), SenderError>> + Send {
        let failed = self.fails.lock().unwrap().pop_front();
        std::future::ready(failed.map_or_else(
            || {
                let sent = messages.into_iter().map(|one| (queue.clone(), one));
                self.sent.lock().unwrap().extend(sent);
                Ok(())
            },
            Err,
        ))
    }
}

/// What `future`, made of fakes, answers when it is polled once.
pub(crate) fn now<F: Future>(future: F) -> F::Output {
    lunarlight_testkit::answered(future).unwrap()
}
