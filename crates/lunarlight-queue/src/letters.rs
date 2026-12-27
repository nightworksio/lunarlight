//! The messages an application keeps set aside, whichever of its queues they
//! are of: what an operator reads, sends again and lets go of.

use std::fmt;
use std::sync::Arc;

use lunarlight_clock::Clock;
use lunarlight_port::Boxed;
use lunarlight_store::{Sql, StoreError};

use crate::backlog::Backlog;
use crate::message::DeadLetter;
use crate::name::{MessageId, QueueName};
use crate::table::Outbox;

/// A table that keeps messages set aside, its database and its clock
/// forgotten.
trait Keeping: Send + Sync {
    fn aside<'a>(
        &'a self,
        queue: &'a QueueName,
        most: u32,
    ) -> Boxed<'a, Result<Vec<DeadLetter>, StoreError>>;

    fn revive<'a>(
        &'a self,
        queue: &'a QueueName,
        id: &'a MessageId,
    ) -> Boxed<'a, Result<bool, StoreError>>;

    fn revive_all<'a>(&'a self, queue: &'a QueueName) -> Boxed<'a, Result<u64, StoreError>>;

    fn discard<'a>(
        &'a self,
        queue: &'a QueueName,
        id: &'a MessageId,
    ) -> Boxed<'a, Result<bool, StoreError>>;
}

/// Whatever keeps an application's queues itself.
impl<B: Backlog + Send> Keeping for B {
    fn aside<'a>(
        &'a self,
        queue: &'a QueueName,
        most: u32,
    ) -> Boxed<'a, Result<Vec<DeadLetter>, StoreError>> {
        Box::pin(Backlog::aside(self, queue, most))
    }

    fn revive<'a>(
        &'a self,
        queue: &'a QueueName,
        id: &'a MessageId,
    ) -> Boxed<'a, Result<bool, StoreError>> {
        Box::pin(Backlog::revive(self, queue, id))
    }

    fn revive_all<'a>(&'a self, queue: &'a QueueName) -> Boxed<'a, Result<u64, StoreError>> {
        Box::pin(Backlog::revive_all(self, queue))
    }

    fn discard<'a>(
        &'a self,
        queue: &'a QueueName,
        id: &'a MessageId,
    ) -> Boxed<'a, Result<bool, StoreError>> {
        Box::pin(Backlog::discard(self, queue, id))
    }
}

impl<S: Sql + Send, C: Clock + Send> Keeping for Outbox<S, C> {
    fn aside<'a>(
        &'a self,
        queue: &'a QueueName,
        most: u32,
    ) -> Boxed<'a, Result<Vec<DeadLetter>, StoreError>> {
        Box::pin(Self::aside(self, queue, most))
    }

    fn revive<'a>(
        &'a self,
        queue: &'a QueueName,
        id: &'a MessageId,
    ) -> Boxed<'a, Result<bool, StoreError>> {
        Box::pin(Self::revive(self, queue, id))
    }

    fn revive_all<'a>(&'a self, queue: &'a QueueName) -> Boxed<'a, Result<u64, StoreError>> {
        Box::pin(Self::revive_all(self, queue))
    }

    fn discard<'a>(
        &'a self,
        queue: &'a QueueName,
        id: &'a MessageId,
    ) -> Boxed<'a, Result<bool, StoreError>> {
        Box::pin(Self::discard(self, queue, id))
    }
}

/// The messages an application keeps set aside: those of the queues it keeps
/// itself, in a table or in another [`Backlog`], and those its outbox's queues
/// refused, each with the queues the application names.
///
/// A queue of the platform's own, of Workers Queues or SQS, sets its
/// messages aside in a queue of dead letters, which the platform's tools
/// read and move back; none of them is here.
#[derive(Debug, Clone, Default)]
pub struct Letters {
    shelves: Vec<Shelf>,
}

impl Letters {
    /// None yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The same, with those that `backlog` keeps of `queues`, a table's or
    /// any other's, on the shelf `queue`.
    #[must_use]
    pub fn queue<B>(self, backlog: Arc<B>, queues: impl IntoIterator<Item = QueueName>) -> Self
    where
        B: Backlog + Send + 'static,
    {
        self.with("queue", backlog, queues)
    }

    /// The same, with those for `queues` that `outbox` keeps, on the shelf
    /// `outbox`.
    #[must_use]
    pub fn outbox<S, C>(
        self,
        outbox: Arc<Outbox<S, C>>,
        queues: impl IntoIterator<Item = QueueName>,
    ) -> Self
    where
        S: Sql + Send + 'static,
        C: Clock + Send + 'static,
    {
        self.with("outbox", outbox, queues)
    }

    /// The same, with the shelf `name`, in place of one of that name.
    fn with(
        mut self,
        name: &'static str,
        kept: Arc<dyn Keeping>,
        queues: impl IntoIterator<Item = QueueName>,
    ) -> Self {
        self.shelves.retain(|shelf| shelf.name != name);
        self.shelves.push(Shelf {
            name,
            queues: queues.into_iter().collect(),
            kept,
        });
        self
    }

    /// Each shelf, in the order it was given.
    #[must_use]
    pub fn shelves(&self) -> &[Shelf] {
        &self.shelves
    }
}

/// The messages one table keeps set aside.
#[derive(Clone)]
pub struct Shelf {
    name: &'static str,
    queues: Vec<QueueName>,
    kept: Arc<dyn Keeping>,
}

/// Its name and its queues, and nothing of its database.
impl fmt::Debug for Shelf {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Shelf")
            .field("name", &self.name)
            .field("queues", &self.queues)
            .finish_non_exhaustive()
    }
}

impl Shelf {
    /// Its name: `queue`, or `outbox` for what an outbox's queues refused.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        self.name
    }

    /// The queues whose messages it keeps, as the application names them.
    #[must_use]
    pub fn queues(&self) -> &[QueueName] {
        &self.queues
    }

    /// The messages of `queue` it keeps set aside, at most `most`, as
    /// [`Backlog::aside`] and [`Outbox::aside`] say. Its future owns what
    /// it needs, as that of every method here does.
    pub fn read(
        &self,
        queue: &QueueName,
        most: u32,
    ) -> Boxed<'static, Result<Vec<DeadLetter>, StoreError>> {
        let (kept, queue) = (Arc::clone(&self.kept), queue.clone());
        Box::pin(async move { kept.aside(&queue, most).await })
    }

    /// Has the message `id` of `queue` tried again, or sent again, as
    /// [`Backlog::revive`] and [`Outbox::revive`] say.
    pub fn revive(
        &self,
        queue: &QueueName,
        id: &MessageId,
    ) -> Boxed<'static, Result<bool, StoreError>> {
        let (kept, queue, id) = (Arc::clone(&self.kept), queue.clone(), id.clone());
        Box::pin(async move { kept.revive(&queue, &id).await })
    }

    /// Has every message of `queue` it keeps tried again, or sent again, as
    /// [`Backlog::revive_all`] and [`Outbox::revive_all`] say.
    pub fn revive_all(&self, queue: &QueueName) -> Boxed<'static, Result<u64, StoreError>> {
        let (kept, queue) = (Arc::clone(&self.kept), queue.clone());
        Box::pin(async move { kept.revive_all(&queue).await })
    }

    /// Lets go of the message `id` of `queue`, as [`Backlog::discard`] and
    /// [`Outbox::discard`] say.
    pub fn discard(
        &self,
        queue: &QueueName,
        id: &MessageId,
    ) -> Boxed<'static, Result<bool, StoreError>> {
        let (kept, queue, id) = (Arc::clone(&self.kept), queue.clone(), id.clone());
        Box::pin(async move { kept.discard(&queue, &id).await })
    }
}

#[cfg(test)]
mod tests;
