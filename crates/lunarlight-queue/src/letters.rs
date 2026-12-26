//! The messages an application's database keeps set aside, whichever of its
//! tables they are in: what an operator reads, sends again and lets go of.

use std::fmt;
use std::sync::Arc;

use lunarlight_clock::Clock;
use lunarlight_port::Boxed;
use lunarlight_store::{Sql, StoreError};

use crate::message::DeadLetter;
use crate::name::{MessageId, QueueName};
use crate::table::{Outbox, SqlQueue};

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

/// Each method of `$table`'s own, its future boxed.
macro_rules! keeping {
    ($table:ident) => {
        impl<S: Sql + Send, C: Clock + Send> Keeping for $table<S, C> {
            fn aside<'a>(
                &'a self,
                queue: &'a QueueName,
                most: u32,
            ) -> Boxed<'a, Result<Vec<DeadLetter>, StoreError>> {
                Box::pin($table::aside(self, queue, most))
            }

            fn revive<'a>(
                &'a self,
                queue: &'a QueueName,
                id: &'a MessageId,
            ) -> Boxed<'a, Result<bool, StoreError>> {
                Box::pin($table::revive(self, queue, id))
            }

            fn revive_all<'a>(
                &'a self,
                queue: &'a QueueName,
            ) -> Boxed<'a, Result<u64, StoreError>> {
                Box::pin($table::revive_all(self, queue))
            }

            fn discard<'a>(
                &'a self,
                queue: &'a QueueName,
                id: &'a MessageId,
            ) -> Boxed<'a, Result<bool, StoreError>> {
                Box::pin($table::discard(self, queue, id))
            }
        }
    };
}

keeping!(SqlQueue);
keeping!(Outbox);

/// The messages an application keeps set aside in its database: those of its
/// queues' table, and those its outbox's queues refused, each table with the
/// queues the application names.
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

    /// The same, with those that `table` keeps of `queues`, on the shelf
    /// `queue`.
    #[must_use]
    pub fn queue<S, C>(
        self,
        table: Arc<SqlQueue<S, C>>,
        queues: impl IntoIterator<Item = QueueName>,
    ) -> Self
    where
        S: Sql + Send + 'static,
        C: Clock + Send + 'static,
    {
        self.with("queue", table, queues)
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
    /// [`SqlQueue::aside`] and [`Outbox::aside`] say. Its future owns what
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
    /// [`SqlQueue::revive`] and [`Outbox::revive`] say.
    pub fn revive(
        &self,
        queue: &QueueName,
        id: &MessageId,
    ) -> Boxed<'static, Result<bool, StoreError>> {
        let (kept, queue, id) = (Arc::clone(&self.kept), queue.clone(), id.clone());
        Box::pin(async move { kept.revive(&queue, &id).await })
    }

    /// Has every message of `queue` it keeps tried again, or sent again, as
    /// [`SqlQueue::revive_all`] and [`Outbox::revive_all`] say.
    pub fn revive_all(&self, queue: &QueueName) -> Boxed<'static, Result<u64, StoreError>> {
        let (kept, queue) = (Arc::clone(&self.kept), queue.clone());
        Box::pin(async move { kept.revive_all(&queue).await })
    }

    /// Lets go of the message `id` of `queue`, as [`SqlQueue::discard`] and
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
