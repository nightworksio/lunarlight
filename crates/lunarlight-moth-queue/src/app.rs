//! The queues of a Moth application: a consumer added for each, kept in
//! the application for its host to hand each delivery to.

use lunarlight_moth::{App, Hold};
use lunarlight_rand::Random;

use crate::consumer::{Consumer, Handler};
use crate::message::Message;
use crate::queues::{Doubled, Queues};

/// What an application gains with this crate: a consumer for each of its
/// queues, and the [`Queues`] its host hands each delivery to.
///
/// The consumers are kept in the application, under the type [`Queues`],
/// as the core keeps what a feature crate adds; the core names no queue.
/// A host reads them once, as it sets up, and binds each queue it has to
/// the consumer of its name.
///
/// ```
/// use lunarlight_json::{New, Node, Step};
/// use lunarlight_moth::App;
/// use lunarlight_moth_queue::{
///     AppQueues, Consumer, Failure, Message, Queue, QueueName, Received, Unfit,
/// };
/// use lunarlight_rand::Undrawn;
///
/// /// A page to fetch again.
/// struct Refetch {
///     url: String,
/// }
///
/// impl Message for Refetch {
///     fn json<R>(&self, write: impl FnOnce(&New<'_>) -> R) -> R {
///         write(&New::Object(vec![("url", New::String(&self.url))]))
///     }
///
///     fn read(node: Node<'_>) -> Result<Self, Unfit> {
///         let url = node.get(Step::Key("url")).and_then(|url| url.as_str());
///         let url = url.ok_or_else(|| Unfit::new("it has no url"))?;
///         Ok(Self { url: url.to_owned() })
///     }
/// }
///
/// let mail = QueueName::new("mail")?;
/// let send = |_: Received<Refetch>| async { Ok::<(), Failure>(()) };
/// let app = App::new(()).queue(Consumer::new(Queue::new(mail.clone()), send, Undrawn))?;
/// let queues = app.queues().ok_or("the application consumes its queue")?;
/// assert_eq!(queues.names().collect::<Vec<_>>(), [&mail]);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub trait AppQueues: Sized {
    /// The application, with `consumer` for its queue.
    ///
    /// # Errors
    ///
    /// [`Doubled`] where the application has a consumer of a queue of that
    /// name already: which of the two a message is for cannot be told.
    fn queue<M, H, R>(self, consumer: Consumer<M, H, R>) -> Result<Self, Doubled>
    where
        M: Message + 'static,
        H: Handler<M> + Send + 'static,
        R: Random + Send + 'static;

    /// Each consumer of the application, by its queue's name: what its host
    /// hands a delivery to. None where it consumes no queue.
    fn queues(&self) -> Option<&Queues>;

    /// Each consumer of the application, taken out of it: for a host that
    /// hands them deliveries beside the application, as AWS Lambda's does.
    /// None where it consumes no queue.
    fn take_queues(&mut self) -> Option<Queues>;
}

impl<C: Send + Sync + 'static, K: Hold> AppQueues for App<C, K> {
    fn queue<M, H, R>(mut self, consumer: Consumer<M, H, R>) -> Result<Self, Doubled>
    where
        M: Message + 'static,
        H: Handler<M> + Send + 'static,
        R: Random + Send + 'static,
    {
        let queues = self.take_queues().unwrap_or_default();
        Ok(self.extend(queues.with(consumer)?))
    }

    fn queues(&self) -> Option<&Queues> {
        self.extension::<Queues>()
    }

    fn take_queues(&mut self) -> Option<Queues> {
        self.take_extension::<Queues>()
    }
}

#[cfg(test)]
mod tests;
