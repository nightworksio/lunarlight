//! What the tests of several modules share.

use std::sync::{Arc, Mutex};

use lunarlight_moth::Line;
use lunarlight_redact::Redactor;
use lunarlight_secret::EnvSecrets;
use lunarlight_testkit::pairs;

use crate::notes::Notes;

/// An environment of `variables`.
pub(crate) fn set(variables: &[(&str, &str)]) -> EnvSecrets {
    EnvSecrets::from_vars(pairs(variables))
}

/// The lines a test reads back.
pub(crate) type Kept = Arc<Mutex<Vec<Line>>>;

/// Notes written into a list, through `redactor`.
pub(crate) fn kept(redactor: Option<Redactor>) -> (Notes, Kept) {
    let written = Arc::new(Mutex::new(Vec::new()));
    let into = Arc::clone(&written);
    let notes = Notes {
        sink: Arc::new(move |line: &Line| into.lock().unwrap().push(line.clone())),
        redactor,
    };
    (notes, written)
}

/// Notes written into a list, through every rule that ships.
pub(crate) fn redacted() -> (Notes, Kept) {
    kept(Redactor::builder().build().ok())
}

/// Each line of `kept` as its level and its text are written.
pub(crate) fn said(kept: &Kept) -> Vec<String> {
    kept.lock().unwrap().iter().map(Line::to_string).collect()
}

/// An errand of a number, the message the tests' queues carry, written as
/// an array of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Errand(pub(crate) u64);

impl lunarlight_queue::Message for Errand {
    fn json<R>(&self, write: impl FnOnce(&lunarlight_json::New<'_>) -> R) -> R {
        let n = self.0.to_string();
        write(&lunarlight_json::New::Array(vec![
            lunarlight_json::New::Number(&n),
        ]))
    }

    fn read(node: lunarlight_json::Node<'_>) -> Result<Self, lunarlight_queue::Unfit> {
        let n = node.get(lunarlight_json::Step::Index(0));
        n.and_then(|n| n.raw().parse().ok())
            .map(Self)
            .ok_or_else(|| lunarlight_queue::Unfit::new("it is no errand"))
    }
}

/// The queue the tests send errands to.
pub(crate) fn errands() -> lunarlight_queue::QueueName {
    lunarlight_queue::QueueName::new("errands").unwrap()
}

/// The queue of the tests' errands.
pub(crate) fn errand_queue() -> lunarlight_queue::Queue<Errand> {
    let envelope = lunarlight_queue::Envelope::new("/errands", "example.errand.sent").unwrap();
    lunarlight_queue::Queue::new(errands(), envelope)
}

/// Sends an errand of each number under its id to `sender`.
#[cfg(feature = "host")]
pub(crate) async fn send(sender: &impl lunarlight_queue::Sender, sent: &[(&str, u64)]) {
    let queue = errand_queue();
    let outgoing = sent
        .iter()
        .map(|(id, n)| {
            let id = lunarlight_queue::MessageId::new(id).unwrap();
            queue.outgoing(id, &Errand(*n)).unwrap()
        })
        .collect();
    sender.send(queue.name(), outgoing).await.unwrap();
}
