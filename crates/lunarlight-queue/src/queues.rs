//! Each consumer of an application, by the name of its queue.

use std::collections::BTreeMap;
use std::fmt;

use lunarlight_port::Boxed;
use lunarlight_rand::Random;

use crate::Tries;
use crate::consumer::{Consumer, Delivery, Handler};
use crate::event::{Envelope, opened};
use crate::message::Message;
use crate::messages;
use crate::name::QueueName;
use crate::tries::{Aside, AsideKind, Verdict};

/// A consumer whatever its message's type, so that one list holds them
/// all.
pub(crate) trait Consuming: Send + Sync {
    /// The tries its queue holds each message to.
    fn tries(&self) -> Tries;

    /// What its queue's messages say of themselves.
    fn envelope(&self) -> &Envelope;

    /// What comes of `delivery`.
    fn delivered(&self, delivery: Delivery) -> Boxed<'_, Verdict>;
}

impl<M, H, R> Consuming for Consumer<M, H, R>
where
    M: Message,
    H: Handler<M> + Send,
    R: Random + Send,
{
    fn tries(&self) -> Tries {
        self.queue().held_to()
    }

    fn envelope(&self) -> &Envelope {
        self.queue().envelope()
    }

    fn delivered(&self, delivery: Delivery) -> Boxed<'_, Verdict> {
        Box::pin(self.deliver(delivery))
    }
}

/// Each consumer of an application, by the name of its queue: what a host
/// is handed a delivery through, with the name of the queue it came from.
#[derive(Default)]
pub struct Queues {
    consumers: BTreeMap<QueueName, Box<dyn Consuming>>,
}

/// The names alone: a consumer shows nothing more.
impl fmt::Debug for Queues {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.consumers.keys()).finish()
    }
}

impl Queues {
    /// No consumer yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The same, with `consumer` for its queue.
    ///
    /// # Errors
    ///
    /// [`Doubled`] where a consumer of a queue of that name is here
    /// already: which of the two a message is for cannot be told.
    pub fn with<M, H, R>(mut self, consumer: Consumer<M, H, R>) -> Result<Self, Doubled>
    where
        M: Message + 'static,
        H: Handler<M> + Send + 'static,
        R: Random + Send + 'static,
    {
        let name = consumer.queue().name().clone();
        if self.consumers.contains_key(&name) {
            return Err(Doubled(name));
        }
        self.consumers.insert(name, Box::new(consumer));
        Ok(self)
    }

    /// The same, with each consumer of `others` as well.
    ///
    /// # Errors
    ///
    /// [`Doubled`] where the two have a consumer of one queue each.
    pub fn and(mut self, others: Self) -> Result<Self, Doubled> {
        for (name, consumer) in others.consumers {
            if self.consumers.contains_key(&name) {
                return Err(Doubled(name));
            }
            self.consumers.insert(name, consumer);
        }
        Ok(self)
    }

    /// The name of each queue that has a consumer, in order.
    pub fn names(&self) -> impl Iterator<Item = &QueueName> {
        self.consumers.keys()
    }

    /// Each queue that has a consumer, in order, and its consumer.
    pub(crate) fn each(&self) -> impl Iterator<Item = (&QueueName, &(dyn Consuming + 'static))> {
        self.consumers
            .iter()
            .map(|(queue, consumer)| (queue, &**consumer))
    }

    /// The tries the queue `queue` holds each message to, where it has a
    /// consumer here.
    #[must_use]
    pub fn tries(&self, queue: &QueueName) -> Option<Tries> {
        self.consumers.get(queue).map(|consumer| consumer.tries())
    }

    /// What comes of `delivery`, from the queue `queue`, as its consumer
    /// says.
    ///
    /// # Errors
    ///
    /// [`Unconsumed`] where `queue` has no consumer here: a host that is
    /// bound to a queue this application no longer reads, or does not yet.
    /// The delivery is the host's to hand back, so that the version that
    /// reads the queue takes it.
    pub async fn deliver(
        &self,
        queue: &QueueName,
        delivery: Delivery,
    ) -> Result<Verdict, Unconsumed> {
        Ok(self.consumer(queue)?.delivered(delivery).await)
    }

    /// The delivery of `body`, which the queue `queue` carried, on its try
    /// numbered `attempt`: known by the id of the event it is, or, for an
    /// event of another source than the queue's own, by one made of its
    /// source and its id. Where it is no event it is set aside as
    /// [`AsideKind::Unreadable`], since no try would read it, under an id
    /// the host has for it.
    ///
    /// # Errors
    ///
    /// [`Unconsumed`] where `queue` has no consumer here, as
    /// [`deliver`](Self::deliver) says: read or not, the delivery is the
    /// host's to hand back.
    pub fn open(
        &self,
        queue: &QueueName,
        body: &str,
        attempt: u32,
    ) -> Result<Result<Delivery, Aside>, Unconsumed> {
        let consumer = self.consumer(queue)?;
        Ok(opened(body)
            .map(|event| Delivery::new(consumer.envelope().identified(&event), body, attempt))
            .map_err(|unreadable| Aside::new(AsideKind::Unreadable, unreadable)))
    }

    /// The consumer of `queue`.
    fn consumer(&self, queue: &QueueName) -> Result<&(dyn Consuming + 'static), Unconsumed> {
        self.consumers
            .get(queue)
            .map(|consumer| &**consumer)
            .ok_or_else(|| Unconsumed::of(queue))
    }
}

/// A queue that was given a second consumer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Doubled(pub(crate) QueueName);

impl Doubled {
    /// The queue.
    #[must_use]
    pub const fn queue(&self) -> &QueueName {
        &self.0
    }

    /// The kind of the error, `doubled`, the one a caller matches.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        "doubled"
    }
}

impl Doubled {
    fn message(&self) -> lunarlight_said::Message<'_> {
        messages::doubled(self.0.as_str())
    }
}

lunarlight_said::says!(Doubled);

impl std::error::Error for Doubled {}

/// A delivery from a queue that has no consumer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unconsumed(QueueName);

impl Unconsumed {
    /// A delivery from `queue`, which has no consumer.
    pub(crate) fn of(queue: &QueueName) -> Self {
        Self(queue.clone())
    }

    /// The queue.
    #[must_use]
    pub const fn queue(&self) -> &QueueName {
        &self.0
    }

    /// The kind of the error, `unconsumed`, the one a caller matches.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        "unconsumed"
    }
}

impl Unconsumed {
    fn message(&self) -> lunarlight_said::Message<'_> {
        messages::unconsumed(self.0.as_str())
    }
}

lunarlight_said::says!(Unconsumed);

impl std::error::Error for Unconsumed {}

#[cfg(test)]
mod tests;
