//! What the tests of several modules share, and of each native host built
//! over this crate: the lines a host says, kept, and the errands the tests'
//! queues carry. Each is written with no panic, as it is built outside the
//! tests too where the `testing` feature is on; a test unwraps what it is
//! handed.

use std::error::Error;
use std::sync::{Arc, Mutex, PoisonError};

use lunarlight_json::{New, Node, Step};
use lunarlight_moth::Line;
use lunarlight_queue::{Envelope, Message, MessageId, Misnamed, Queue, QueueName, Sender, Unfit};
use lunarlight_redact::Redactor;

use crate::notes::Notes;

/// Why an errand could not be made or sent.
pub type Unsent = Box<dyn Error + Send + Sync>;

/// The lines a test reads back.
pub type Kept = Arc<Mutex<Vec<Line>>>;

/// Notes written into a list, through `redactor`.
#[must_use]
pub fn kept(redactor: Option<Redactor>) -> (Notes, Kept) {
    let written = Arc::new(Mutex::new(Vec::new()));
    let into = Arc::clone(&written);
    let notes = Notes {
        sink: Arc::new(move |line: &Line| {
            let mut lines = into.lock().unwrap_or_else(PoisonError::into_inner);
            lines.push(line.clone());
        }),
        redactor,
    };
    (notes, written)
}

/// Notes written into a list, through every rule that ships.
#[must_use]
pub fn redacted() -> (Notes, Kept) {
    kept(Redactor::builder().build().ok())
}

/// Each line of `kept` as its level and its text are written.
#[must_use]
pub fn said(kept: &Kept) -> Vec<String> {
    let lines = kept.lock().unwrap_or_else(PoisonError::into_inner);
    lines.iter().map(Line::to_string).collect()
}

/// An errand of a number, the message the tests' queues carry, written as
/// an array of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Errand(pub u64);

impl Message for Errand {
    fn json<R>(&self, write: impl FnOnce(&New<'_>) -> R) -> R {
        let n = self.0.to_string();
        write(&New::Array(vec![New::Number(&n)]))
    }

    fn read(node: Node<'_>) -> Result<Self, Unfit> {
        let n = node.get(Step::Index(0));
        n.and_then(|n| n.raw().parse().ok())
            .map(Self)
            .ok_or_else(|| Unfit::new("it is no errand"))
    }
}

/// The queue the tests send errands to.
///
/// # Errors
///
/// None: its name is one a queue may have.
pub fn errands() -> Result<QueueName, Misnamed> {
    QueueName::new("errands")
}

/// The queue of the tests' errands.
///
/// # Errors
///
/// None: its name and its envelope are ones a queue may have.
pub fn errand_queue() -> Result<Queue<Errand>, Unsent> {
    let envelope = Envelope::new("/errands", "example.errand.sent")?;
    Ok(Queue::new(errands()?, envelope))
}

/// Sends an errand of each number under its id to `sender`.
///
/// # Errors
///
/// Where an id is none a message may have, or `sender` refused them.
pub async fn send(sender: &impl Sender, sent: &[(&str, u64)]) -> Result<(), Unsent> {
    let queue = errand_queue()?;
    let mut outgoing = Vec::new();
    for (id, n) in sent {
        let id = MessageId::new(id)?;
        outgoing.push(queue.outgoing(id, &Errand(*n))?);
    }
    sender.send(queue.name(), outgoing).await?;
    Ok(())
}
