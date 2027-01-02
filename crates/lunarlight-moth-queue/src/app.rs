//! The queues of a Moth application: a consumer added for each, kept in
//! the application for its host to hand each delivery to.

use std::fmt;

use lunarlight_moth::{App, Feature, Hold};
use lunarlight_queue::{Backlog, Consumer, Doubled, Handler, Letters, Message, Queues, Receivers};
use lunarlight_rand::Random;

/// What an application gains with this crate: a consumer for each of its
/// queues, and the [`Queues`] its host hands each delivery to.
///
/// The consumers are a part of the application, its [`Consumers`], as the
/// core keeps what a feature crate adds; the core names no queue. A host
/// reads them once, as it sets up, and binds each queue it has to the
/// consumer of its name. One that delivers no message does not say that it
/// runs them, and refuses to start the application.
///
/// ```
/// use lunarlight_json::{New, Node, Step};
/// use lunarlight_moth::App;
/// use lunarlight_moth_queue::AppQueues;
/// use lunarlight_queue::{
///     Consumer, Envelope, WorkError, Message, Queue, QueueName, Received, Unfit,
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
/// let send = |_: Received<Refetch>| async { Ok::<(), WorkError>(()) };
/// let refetch = Envelope::new("https://notes.example/pages", "example.notes.page.refetch")?;
/// let queue = Queue::new(mail.clone(), refetch);
/// let app = App::new(()).queue(Consumer::new(queue, send, Undrawn))?;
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

    /// The application, with a consumer for each of `receivers`: every one
    /// of an event's, which its handlers send through
    /// [`Receivers::topic`]. So a receiver that is listed is one that is
    /// consumed.
    ///
    /// # Errors
    ///
    /// [`Doubled`] where the application has a consumer of a receiver's
    /// queue already.
    fn receivers<M: Message + 'static>(self, receivers: Receivers<M>) -> Result<Self, Doubled>;

    /// Each consumer of the application, by its queue's name: what its host
    /// hands a delivery to. None where it consumes no queue.
    fn queues(&self) -> Option<&Queues>;

    /// Each consumer of the application, taken out of it: for a host that
    /// hands them deliveries beside the application, as AWS Lambda's does.
    /// None where it consumes no queue.
    fn take_queues(&mut self) -> Option<Queues>;

    /// The application, which does not start where `queue` loses its messages
    /// with the process, as [`Backlog::lasts`] says: for a host whose every
    /// event may reach another process, which would find none of the messages
    /// the one before it sent.
    #[must_use]
    fn over_lasting(self, queue: &impl Backlog) -> Self;

    /// The application, whose messages set aside are `letters`: the tables
    /// of its database that keep them, each with the queues it names, in
    /// place of any it kept. What the `letters` commands of `moth-cli` read,
    /// and no host.
    ///
    /// ```
    /// use std::sync::Arc;
    /// use std::time::Duration;
    ///
    /// use lunarlight_moth::App;
    /// use lunarlight_moth_queue::AppQueues;
    /// use lunarlight_queue::{Letters, QueueName, SqlQueue};
    /// use lunarlight_store::Dialect;
    /// use lunarlight_testkit::{ScriptedSql, StoppedClock};
    ///
    /// let mail = QueueName::new("mail")?;
    /// let sql = Arc::new(ScriptedSql::new(Dialect::Postgres));
    /// let table = SqlQueue::new(sql, StoppedClock::default(), Duration::from_mins(1))?;
    /// let letters = Letters::new().queue(Arc::new(table), [mail]);
    /// let app = App::new(()).keep_letters(letters);
    /// assert!(app.letters().is_some());
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    fn keep_letters(self, letters: Letters) -> Self;

    /// The messages the application keeps set aside, where it says where
    /// they are.
    fn letters(&self) -> Option<&Letters>;
}

/// The consumers of an application's queues, as the part of it they are:
/// what a host that delivers messages names among what it runs, and what
/// [`AppQueues`] adds to and reads.
#[derive(Debug, Default)]
pub struct Consumers(Queues);

impl Feature for Consumers {
    fn work(&self) -> Option<&'static str> {
        Some("the consumers of its queues")
    }
}

/// Where an application's messages set aside are kept, as the part of it
/// they are: what [`AppQueues::keep_letters`] keeps. They wait for an
/// operator, so they are no work of a host's.
#[derive(Debug, Default)]
pub struct SetAside(Letters);

impl Feature for SetAside {
    fn work(&self) -> Option<&'static str> {
        None
    }
}

/// Why a queue kept in a process's memory is refused.
#[derive(Debug)]
struct Forgets;

impl fmt::Display for Forgets {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(
            "the queue is kept in a process's memory, and another event may reach another process",
        )
    }
}

impl std::error::Error for Forgets {}

impl<C: Send + Sync + 'static, K: Hold> AppQueues for App<C, K> {
    fn queue<M, H, R>(mut self, consumer: Consumer<M, H, R>) -> Result<Self, Doubled>
    where
        M: Message + 'static,
        H: Handler<M> + Send + 'static,
        R: Random + Send + 'static,
    {
        let queues = self.take_queues().unwrap_or_default();
        Ok(self.keep(Consumers(queues.with(consumer)?)))
    }

    fn receivers<M: Message + 'static>(mut self, receivers: Receivers<M>) -> Result<Self, Doubled> {
        let queues = self.take_queues().unwrap_or_default();
        Ok(self.keep(Consumers(queues.and(receivers.into_queues())?)))
    }

    fn queues(&self) -> Option<&Queues> {
        self.feature::<Consumers>().map(|consumers| &consumers.0)
    }

    fn take_queues(&mut self) -> Option<Queues> {
        self.take_feature::<Consumers>()
            .map(|consumers| consumers.0)
    }

    fn over_lasting(self, queue: &impl Backlog) -> Self {
        let lasts = if queue.lasts() { Ok(()) } else { Err(Forgets) };
        self.starting("the queue's store", std::future::ready(lasts))
    }

    fn keep_letters(self, letters: Letters) -> Self {
        self.keep(SetAside(letters))
    }

    fn letters(&self) -> Option<&Letters> {
        self.feature::<SetAside>().map(|kept| &kept.0)
    }
}

#[cfg(test)]
mod tests;
