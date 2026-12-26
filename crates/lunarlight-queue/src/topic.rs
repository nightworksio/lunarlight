//! One event and each of its receivers: a queue for each, so that each is
//! tried again alone.

use std::fmt;
use std::marker::PhantomData;

use lunarlight_clock::Clock;
use lunarlight_rand::Random;
use lunarlight_store::{Sql, Statement};

use crate::consumer::{Consumer, Handler};
use crate::event::Envelope;
use crate::message::Message;
use crate::name::{MessageId, QueueName};
use crate::queues::{Doubled, Queues};
use crate::sender::{Outgoing, Queue, Sender, SenderError, outgoing};
use crate::table::{Outbox, SqlQueue};
use crate::tries::Tries;

/// The receivers of one event, listed in one place: each a queue of its own,
/// the tries it is held to and the handler of what reaches it.
///
/// An order placed is told to what sends the mail, what counts the stock and
/// what keeps the figures. Each has the event in a queue of its own, so one
/// that fails is tried again alone, is set aside alone, and holds up no
/// other. None is found by itself: a receiver is one because it is written
/// here.
///
/// A receiver added later is sent the events from then on, and none from
/// before: nothing keeps an event that every receiver of its time was sent.
/// One taken out leaves in its queue what it had not done.
///
/// Every receiver is handed the event under the same id. So two that keep
/// what they did in one place key it by their own name as well.
///
/// [`topic`](Self::topic) is what an application sends the event through.
pub struct Receivers<M> {
    topic: Topic<M>,
    queues: Queues,
}

/// The event and its receivers by their names: a handler shows nothing.
impl<M> fmt::Debug for Receivers<M> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Receivers")
            .field("topic", &self.topic)
            .finish_non_exhaustive()
    }
}

impl<M: Message + 'static> Receivers<M> {
    /// The event `envelope` says, which nothing receives yet.
    #[must_use]
    pub fn new(envelope: Envelope) -> Self {
        Self {
            topic: Topic {
                envelope,
                receivers: Vec::new(),
                message: PhantomData,
            },
            queues: Queues::new(),
        }
    }

    /// The same, received in the queue `name` as well, by `handler`, each
    /// event tried as `tries` says, each wait moved by a draw from `random`.
    ///
    /// # Errors
    ///
    /// [`Doubled`] where a receiver of that queue is here already: the two
    /// would share its events and not each have them.
    pub fn with<H, R>(
        mut self,
        name: QueueName,
        tries: Tries,
        handler: H,
        random: R,
    ) -> Result<Self, Doubled>
    where
        H: Handler<M> + Send + 'static,
        R: Random + Send + 'static,
    {
        let queue = Queue::new(name.clone(), self.topic.envelope.clone()).tries(tries);
        self.queues = self.queues.with(Consumer::new(queue, handler, random))?;
        self.topic.receivers.push(name);
        Ok(self)
    }

    /// What the event is sent through, to each receiver listed so far.
    #[must_use]
    pub fn topic(&self) -> Topic<M> {
        self.topic.clone()
    }

    /// The consumer of each receiver, for a host to hand each delivery to.
    #[must_use]
    pub fn into_queues(self) -> Queues {
        self.queues
    }
}

/// One event, sent to each of the [`Receivers`] it was made of.
pub struct Topic<M> {
    envelope: Envelope,
    receivers: Vec<QueueName>,
    message: PhantomData<fn() -> M>,
}

impl<M> fmt::Debug for Topic<M> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Topic")
            .field("envelope", &self.envelope)
            .field("receivers", &self.receivers)
            .finish()
    }
}

impl<M> Clone for Topic<M> {
    fn clone(&self) -> Self {
        Self {
            envelope: self.envelope.clone(),
            receivers: self.receivers.clone(),
            message: PhantomData,
        }
    }
}

impl<M: Message> Topic<M> {
    /// The queue of each receiver, in the order they were listed.
    #[must_use]
    pub fn receivers(&self) -> &[QueueName] {
        &self.receivers
    }

    /// `message` as the event each receiver is sent, under `id`.
    ///
    /// # Errors
    ///
    /// As [`Queue::outgoing`] says.
    pub fn outgoing(&self, id: MessageId, message: &M) -> Result<Outgoing, SenderError> {
        outgoing(&self.envelope, id, message)
    }

    /// Sends `event` to each receiver through `sender`, to each of them
    /// whether or not another's queue took it.
    ///
    /// Where the database holds the queues or an outbox, the statements of
    /// [`sent`](Self::sent) and [`written`](Self::written) reach every
    /// receiver or none. Here some may have the event where this fails: sent
    /// again under its id, it reaches the others, and those that have it do
    /// its work once as they do any message's that is delivered twice.
    ///
    /// # Errors
    ///
    /// The first that a queue failed with, once every receiver was sent it.
    pub async fn send<S: Sender + ?Sized>(
        &self,
        sender: &S,
        event: &Outgoing,
    ) -> Result<(), SenderError> {
        let mut all = Ok(());
        for receiver in &self.receivers {
            let sent = sender.send(receiver, vec![event.clone()]).await;
            all = all.and(sent);
        }
        all
    }

    /// The statements that send `event` to each receiver in the queues'
    /// `table`: some of the transaction that saves what happened.
    #[must_use]
    pub fn sent<S: Sql, C: Clock>(
        &self,
        table: &SqlQueue<S, C>,
        event: &Outgoing,
    ) -> Vec<Statement> {
        self.receivers
            .iter()
            .map(|receiver| table.statement(receiver, event))
            .collect()
    }

    /// The statements that write `event`, about `about`, in `outbox` for
    /// each receiver: some of the transaction that saves what happened. Each
    /// is relayed alone, so a queue that is away holds up its own receiver.
    #[must_use]
    pub fn written<S: Sql, C: Clock>(
        &self,
        outbox: &Outbox<S, C>,
        about: &str,
        event: &Outgoing,
    ) -> Vec<Statement> {
        self.receivers
            .iter()
            .map(|receiver| outbox.statement(receiver, about, event))
            .collect()
    }
}

#[cfg(test)]
mod tests;
